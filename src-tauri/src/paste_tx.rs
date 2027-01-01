//! Windows reliable paste: receipt-sequenced delayed-render clipboard.
//!
//! Ported from Handy's `paste_tx` (GPL-3.0-or-later). Instead of restoring the
//! previous clipboard after a fixed delay, the transcript is published as a
//! delayed-render clipboard promise (`SetClipboardData(CF_UNICODETEXT, NULL)`)
//! owned by a hidden message-only window. Windows sends `WM_RENDERFORMAT`
//! when the target application actually reads the clipboard, and that read is
//! our receipt. We restore the snapshot only after reads go quiet and only
//! while we still own the clipboard, so slowly-loading web apps never get the
//! old clipboard pasted over the transcript.
//!
//! Other platforms keep their existing paste paths.

#[cfg(target_os = "windows")]
mod win {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex, Once};
    use std::thread;
    use std::time::{Duration, Instant};

    use enigo::{Direction, Enigo, Key, Keyboard, Settings as EnigoSettings};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{
        GlobalFree, SetLastError, ERROR_SUCCESS, HANDLE, HGLOBAL, HINSTANCE, HWND, LPARAM,
        LRESULT, WPARAM,
    };
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
        GetClipboardOwner, GetClipboardSequenceNumber, OpenClipboard,
        RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows::Win32::System::Ole::{
        CF_BITMAP, CF_DSPBITMAP, CF_DSPENHMETAFILE, CF_DSPMETAFILEPICT, CF_DSPTEXT, CF_ENHMETAFILE,
        CF_OWNERDISPLAY, CF_PALETTE, CF_UNICODETEXT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CopyImage, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, KillTimer, PostQuitMessage, RegisterClassW, SetTimer,
        SetWindowLongPtrW, GDI_IMAGE_TYPE, GWLP_USERDATA, HWND_MESSAGE, IMAGE_FLAGS, MSG,
        WINDOW_EX_STYLE, WINDOW_STYLE, WM_DESTROYCLIPBOARD, WM_RENDERALLFORMATS, WM_RENDERFORMAT,
        WM_TIMER, WNDCLASSW,
    };

    use crate::settings::PasteMethod;

    const CLASS_NAME: PCWSTR = w!("YouKnowAsrPasteTxWindow");
    const TIMER_ID: usize = 1;
    const TIMER_INTERVAL_MS: u32 = 25;
    const MAX_FORMAT_BYTES: usize = 64 * 1024 * 1024;
    const QUIET_PERIOD: Duration = Duration::from_millis(200);
    const RESTORE_TIMEOUT: Duration = Duration::from_secs(8);
    const FAILED_INJECTION_TIMEOUT: Duration = Duration::from_millis(500);
    const CHORD_HOLD_MS: u64 = 100;

    const IMAGE_BITMAP_TYPE: GDI_IMAGE_TYPE = GDI_IMAGE_TYPE(0);
    const LR_CREATEDIBSECTION_FLAG: IMAGE_FLAGS = IMAGE_FLAGS(0x2000);

    struct SavedFormat {
        format: u32,
        data: Vec<u8>,
    }

    #[derive(Debug)]
    struct TxState {
        published_at: Instant,
        injected_at: Option<Instant>,
        injection_failed: bool,
        receipts: Vec<Instant>,
        ownership_lost: bool,
        cancelled: bool,
    }

    impl TxState {
        fn new() -> Self {
            Self {
                published_at: Instant::now(),
                injected_at: None,
                injection_failed: false,
                receipts: Vec::new(),
                ownership_lost: false,
                cancelled: false,
            }
        }

        fn record_receipt(&mut self, at: Instant) {
            self.receipts.push(at);
        }

        fn last_receipt_after_injection(&self) -> Option<Instant> {
            let injected = self.injected_at?;
            self.receipts.iter().copied().rev().find(|t| *t >= injected)
        }

        fn any_receipt_after_injection(&self) -> bool {
            self.last_receipt_after_injection().is_some()
        }
    }

    enum WaitDecision {
        KeepWaiting,
        Finish,
    }

    fn evaluate(state: &TxState, now: Instant) -> WaitDecision {
        if state.ownership_lost || state.cancelled {
            return WaitDecision::Finish;
        }
        if let Some(last) = state.last_receipt_after_injection() {
            if now.duration_since(last) >= QUIET_PERIOD {
                return WaitDecision::Finish;
            }
        }
        let deadline = if state.injection_failed {
            FAILED_INJECTION_TIMEOUT
        } else {
            RESTORE_TIMEOUT
        };
        if now.duration_since(state.published_at) >= deadline {
            return WaitDecision::Finish;
        }
        WaitDecision::KeepWaiting
    }

    struct WinTxShared {
        state: Mutex<TxState>,
        text: String,
        snapshot: Mutex<Vec<SavedFormat>>,
        saved_bitmap: Mutex<Option<usize>>,
        sequence: Mutex<u32>,
        /// True when the transcript should be left on the clipboard as plain
        /// text instead of restoring the snapshot (`restore_clipboard = false`,
        /// or the chord failed and the user needs the text to paste manually).
        preserve_transcript: AtomicBool,
    }

    static PENDING: Mutex<Option<Arc<WinTxShared>>> = Mutex::new(None);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn shared_ptr(hwnd: HWND) -> *const WinTxShared {
        unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WinTxShared }
    }

    unsafe fn render_text(shared: &WinTxShared) {
        let wide_text: Vec<u16> = shared
            .text
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let Ok(hg) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, wide_text.len() * 2) }) else {
            return;
        };
        let ptr = unsafe { GlobalLock(hg) } as *mut u16;
        if ptr.is_null() {
            let _ = unsafe { GlobalFree(Some(hg)) };
            return;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(wide_text.as_ptr(), ptr, wide_text.len());
            let _ = GlobalUnlock(hg);
        }
        if unsafe { SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(hg.0))) }.is_err() {
            let _ = unsafe { GlobalFree(Some(hg)) };
        }
    }

    unsafe extern "system" fn paste_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let shared = unsafe { shared_ptr(hwnd) };
        match msg {
            WM_RENDERFORMAT => {
                if !shared.is_null() {
                    let shared = unsafe { &*shared };
                    if let Ok(mut st) = shared.state.lock() {
                        st.record_receipt(Instant::now());
                    }
                    if wparam.0 as u32 == CF_UNICODETEXT.0 as u32 {
                        unsafe { render_text(shared) };
                    }
                }
                LRESULT(0)
            }
            WM_RENDERALLFORMATS => {
                if !shared.is_null() {
                    let shared = unsafe { &*shared };
                    if unsafe { OpenClipboard(Some(hwnd)) }.is_ok() {
                        if unsafe { GetClipboardOwner() }
                            .map(|owner| owner == hwnd)
                            .unwrap_or(false)
                        {
                            unsafe { render_text(shared) };
                        }
                        let _ = unsafe { CloseClipboard() };
                    }
                }
                LRESULT(0)
            }
            WM_DESTROYCLIPBOARD => {
                if !shared.is_null() {
                    if let Ok(mut st) = unsafe { (&*shared).state.lock() } {
                        st.ownership_lost = true;
                    }
                }
                LRESULT(0)
            }
            WM_TIMER => {
                if !shared.is_null() {
                    unsafe { on_timer(hwnd, &*shared) };
                }
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    fn ensure_window_class(hinstance: HINSTANCE) {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(paste_wnd_proc),
                hInstance: hinstance,
                lpszClassName: CLASS_NAME,
                ..Default::default()
            };
            unsafe {
                RegisterClassW(&wc);
            }
        });
    }

    fn flush_pending() {
        let previous = match PENDING.lock() {
            Ok(mut slot) => slot.take(),
            Err(_) => None,
        };
        let Some(previous) = previous else {
            return;
        };
        {
            let Ok(mut st) = previous.state.lock() else {
                return;
            };
            st.cancelled = true;
        }
        let sequence = *previous.sequence.lock().unwrap();
        let still_ours = unsafe { GetClipboardSequenceNumber() } == sequence;
        if still_ours {
            unsafe { settle_clipboard(&previous) };
        }
    }

    unsafe fn settle_clipboard(shared: &WinTxShared) {
        if shared.preserve_transcript.load(Ordering::Acquire) {
            if unsafe { OpenClipboard(None) }.is_err() {
                return;
            }
            let _ = unsafe { EmptyClipboard() };
            unsafe { render_text(shared) };
            let _ = unsafe { CloseClipboard() };
            return;
        }
        unsafe { restore_snapshot(shared) };
    }

    unsafe fn restore_snapshot(shared: &WinTxShared) {
        if unsafe { OpenClipboard(None) }.is_err() {
            return;
        }
        let _ = unsafe { EmptyClipboard() };
        if let Ok(formats) = shared.snapshot.lock() {
            for saved in formats.iter() {
                if saved.data.is_empty() {
                    continue;
                }
                let Ok(hg) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, saved.data.len()) }) else {
                    continue;
                };
                let ptr = unsafe { GlobalLock(hg) } as *mut u8;
                if ptr.is_null() {
                    let _ = unsafe { GlobalFree(Some(hg)) };
                    continue;
                }
                unsafe {
                    std::ptr::copy_nonoverlapping(saved.data.as_ptr(), ptr, saved.data.len());
                    let _ = GlobalUnlock(hg);
                }
                if unsafe { SetClipboardData(saved.format, Some(HANDLE(hg.0))) }.is_err() {
                    let _ = unsafe { GlobalFree(Some(hg)) };
                }
            }
        }
        if let Ok(mut bitmap) = shared.saved_bitmap.lock() {
            if let Some(raw) = bitmap.take() {
                let _ = unsafe {
                    SetClipboardData(CF_BITMAP.0 as u32, Some(HANDLE(raw as *mut _)))
                };
            }
        }
        let _ = unsafe { CloseClipboard() };
    }

    unsafe fn snapshot_clipboard(hwnd: HWND, shared: &WinTxShared) -> Result<(), String> {
        unsafe { OpenClipboard(Some(hwnd)) }
            .map_err(|e| format!("OpenClipboard failed: {e}"))?;
        let mut formats = Vec::new();
        let mut format = 0u32;
        loop {
            format = unsafe { EnumClipboardFormats(format) };
            if format == 0 {
                break;
            }
            if format == CF_BITMAP.0 as u32 {
                if let Ok(handle) = unsafe { GetClipboardData(CF_BITMAP.0 as u32) } {
                    if let Ok(copy) = unsafe {
                        CopyImage(
                            handle,
                            IMAGE_BITMAP_TYPE,
                            0,
                            0,
                            LR_CREATEDIBSECTION_FLAG,
                        )
                    } {
                        if let Ok(mut slot) = shared.saved_bitmap.lock() {
                            *slot = Some(copy.0 as usize);
                        }
                    }
                }
                continue;
            }
            if format == CF_ENHMETAFILE.0 as u32
                || format == CF_DSPENHMETAFILE.0 as u32
                || format == CF_DSPBITMAP.0 as u32
                || format == CF_DSPMETAFILEPICT.0 as u32
                || format == CF_DSPTEXT.0 as u32
                || format == CF_OWNERDISPLAY.0 as u32
                || format == CF_PALETTE.0 as u32
            {
                continue;
            }
            if let Ok(handle) = unsafe { GetClipboardData(format) } {
                let hg = HGLOBAL(handle.0);
                let size = unsafe { GlobalSize(hg) };
                if size == 0 || size > MAX_FORMAT_BYTES {
                    continue;
                }
                let ptr = unsafe { GlobalLock(hg) } as *const u8;
                if ptr.is_null() {
                    continue;
                }
                let data = unsafe { std::slice::from_raw_parts(ptr, size) }.to_vec();
                let _ = unsafe { GlobalUnlock(hg) };
                formats.push(SavedFormat { format, data });
            }
        }
        let _ = unsafe { CloseClipboard() };
        if let Ok(mut slot) = shared.snapshot.lock() {
            *slot = formats;
        }
        Ok(())
    }

    unsafe fn publish(hwnd: HWND) -> Result<u32, String> {
        unsafe { OpenClipboard(Some(hwnd)) }
            .map_err(|e| format!("OpenClipboard failed: {e}"))?;
        let published = unsafe { publish_formats() };
        let closed = unsafe { CloseClipboard() };
        published?;
        closed.map_err(|e| format!("CloseClipboard failed: {e}"))?;
        Ok(unsafe { GetClipboardSequenceNumber() })
    }

    unsafe fn publish_formats() -> Result<(), String> {
        unsafe { EmptyClipboard() }.map_err(|e| format!("EmptyClipboard failed: {e}"))?;

        for (name, value) in [
            ("ExcludeClipboardContentFromMonitorProcessing", 1u32),
            ("CanIncludeInClipboardHistory", 0u32),
            ("CanUploadToCloudClipboard", 0u32),
        ] {
            let name_wide = wide(name);
            let format = unsafe { RegisterClipboardFormatW(PCWSTR(name_wide.as_ptr())) };
            if format == 0 {
                continue;
            }
            if let Ok(hg) = unsafe { GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of::<u32>()) } {
                let ptr = unsafe { GlobalLock(hg) } as *mut u32;
                if !ptr.is_null() {
                    unsafe {
                        *ptr = value;
                        let _ = GlobalUnlock(hg);
                    }
                    if unsafe { SetClipboardData(format, Some(HANDLE(hg.0))) }.is_err() {
                        let _ = unsafe { GlobalFree(Some(hg)) };
                    }
                } else {
                    let _ = unsafe { GlobalFree(Some(hg)) };
                }
            }
        }

        unsafe { SetLastError(ERROR_SUCCESS) };
        if let Err(e) = unsafe { SetClipboardData(CF_UNICODETEXT.0 as u32, None) } {
            if e.code().is_err() {
                return Err(format!("SetClipboardData failed: {e}"));
            }
        }
        Ok(())
    }

    unsafe fn on_timer(_hwnd: HWND, shared: &WinTxShared) {
        let now = Instant::now();
        let finish = {
            let Ok(mut st) = shared.state.lock() else {
                return;
            };
            if st.cancelled {
                true
            } else {
                match evaluate(&st, now) {
                    WaitDecision::KeepWaiting => false,
                    WaitDecision::Finish => {
                        st.cancelled = true;
                        true
                    }
                }
            }
        };
        if !finish {
            return;
        }
        let ownership_lost = {
            let Ok(st) = shared.state.lock() else {
                return;
            };
            st.ownership_lost
        };
        let sequence = *shared.sequence.lock().unwrap();
        let still_ours = !ownership_lost && unsafe { GetClipboardSequenceNumber() } == sequence;
        if still_ours {
            unsafe { settle_clipboard(shared) };
        }
        if let Ok(mut slot) = PENDING.lock() {
            let is_us = slot
                .as_ref()
                .map(|pending| Arc::as_ptr(pending) as *const WinTxShared == shared as *const _)
                .unwrap_or(false);
            if is_us {
                *slot = None;
            }
        }
        unsafe { PostQuitMessage(0) };
    }

    unsafe fn destroy_window_and_shared(hwnd: HWND) {
        let ptr = unsafe { shared_ptr(hwnd) };
        let _ = unsafe { DestroyWindow(hwnd) };
        if !ptr.is_null() {
            drop(unsafe { Arc::from_raw(ptr) });
        }
    }

    fn pump_thread(shared: Arc<WinTxShared>, ready: mpsc::Sender<Result<(), String>>) {
        unsafe {
            flush_pending();

            let hinstance = match GetModuleHandleW(PCWSTR::null()) {
                Ok(hmodule) => HINSTANCE(hmodule.0),
                Err(e) => {
                    let _ = ready.send(Err(format!("GetModuleHandle failed: {e}")));
                    return;
                }
            };
            ensure_window_class(hinstance);

            let hwnd = match CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS_NAME,
                w!("YouKnowASR Paste"),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(hinstance),
                None,
            ) {
                Ok(hwnd) => hwnd,
                Err(e) => {
                    let _ = ready.send(Err(format!("CreateWindowEx failed: {e}")));
                    return;
                }
            };
            SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Arc::into_raw(shared.clone()) as *const _ as isize,
            );

            let published = match snapshot_clipboard(hwnd, &shared) {
                Ok(()) => match publish(hwnd) {
                    Ok(sequence) => Ok(sequence),
                    Err(e) => {
                        restore_snapshot(&shared);
                        Err(e)
                    }
                },
                Err(e) => Err(e),
            };
            let sequence = match published {
                Ok(sequence) => sequence,
                Err(e) => {
                    destroy_window_and_shared(hwnd);
                    let _ = ready.send(Err(e));
                    return;
                }
            };
            *shared.sequence.lock().unwrap() = sequence;
            shared.state.lock().unwrap().published_at = Instant::now();
            if let Ok(mut slot) = PENDING.lock() {
                *slot = Some(shared.clone());
            }
            let _ = SetTimer(Some(hwnd), TIMER_ID, TIMER_INTERVAL_MS, None);
            let _ = ready.send(Ok(()));

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = DispatchMessageW(&msg);
            }

            let _ = KillTimer(Some(hwnd), TIMER_ID);
            destroy_window_and_shared(hwnd);
        }
    }

    fn send_chord(method: PasteMethod) -> Result<(), String> {
        let mut enigo =
            Enigo::new(&EnigoSettings::default()).map_err(|e| format!("enigo init: {e}"))?;
        let send_v = |enigo: &mut Enigo, shift: bool| -> Result<(), String> {
            enigo
                .key(Key::Control, Direction::Press)
                .map_err(|e| e.to_string())?;
            if shift {
                if let Err(e) = enigo.key(Key::Shift, Direction::Press) {
                    let _ = enigo.key(Key::Control, Direction::Release);
                    return Err(e.to_string());
                }
            }
            let res = enigo
                .key(Key::Other(0x56), Direction::Click)
                .map_err(|e| e.to_string());
            thread::sleep(Duration::from_millis(CHORD_HOLD_MS));
            if shift {
                let _ = enigo.key(Key::Shift, Direction::Release);
            }
            let _ = enigo.key(Key::Control, Direction::Release);
            res
        };
        match method {
            PasteMethod::CtrlV => send_v(&mut enigo, false),
            PasteMethod::CtrlShiftV => send_v(&mut enigo, true),
            PasteMethod::ShiftInsert => {
                enigo
                    .key(Key::Shift, Direction::Press)
                    .map_err(|e| e.to_string())?;
                let res = enigo
                    .key(Key::Other(0x2D), Direction::Click)
                    .map_err(|e| e.to_string());
                thread::sleep(Duration::from_millis(CHORD_HOLD_MS));
                let _ = enigo.key(Key::Shift, Direction::Release);
                res
            }
            PasteMethod::CopyOnly => Ok(()),
        }
    }

    pub fn try_reliable_paste(
        text: &str,
        method: PasteMethod,
        restore_clipboard: bool,
    ) -> Result<bool, String> {
        let shared = Arc::new(WinTxShared {
            state: Mutex::new(TxState::new()),
            text: text.to_string(),
            snapshot: Mutex::new(Vec::new()),
            saved_bitmap: Mutex::new(None),
            sequence: Mutex::new(0),
            preserve_transcript: AtomicBool::new(!restore_clipboard),
        });

        let (ready_tx, ready_rx) = mpsc::channel();
        let shared_for_pump = shared.clone();
        thread::Builder::new()
            .name("youknowasr-paste-tx".into())
            .spawn(move || pump_thread(shared_for_pump, ready_tx))
            .map_err(|e| format!("spawn paste worker: {e}"))?;

        match ready_rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(e),
            Err(_) => return Err("reliable paste worker died before publishing".to_string()),
        }

        // Mark injection *before* sending: the chord holds modifiers for
        // ~100ms and a fast target may legitimately read while held.
        shared.state.lock().unwrap().injected_at = Some(Instant::now());
        match send_chord(method) {
            Ok(()) => Ok(true),
            Err(_) => {
                // Leave the transcript on the clipboard so the user can paste
                // manually; the worker settles it as plain text shortly.
                shared.preserve_transcript.store(true, Ordering::Release);
                if let Ok(mut st) = shared.state.lock() {
                    st.injection_failed = true;
                }
                Ok(false)
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub use win::try_reliable_paste;
