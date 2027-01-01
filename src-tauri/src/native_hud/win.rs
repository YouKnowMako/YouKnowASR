//! Win32 layered-window host for the native HUD (per-pixel alpha, click-through).

use super::canvas::Canvas;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW,
    MonitorFromPoint, ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO,
    BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, HMONITOR,
    MONITORINFO, MONITOR_DEFAULTTOPRIMARY, RGBQUAD,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos,
    GetWindowLongPtrW, LoadCursorW, PeekMessageW, PostQuitMessage, RegisterClassW, SetWindowLongPtrW,
    ShowWindow, TranslateMessage, UpdateLayeredWindow, GWL_EXSTYLE, IDC_ARROW, MSG, PM_REMOVE,
    SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEWHEEL,
    WNDCLASSW,
    WINDOW_EX_STYLE, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Mutex;

static CLICK_CANCEL: AtomicBool = AtomicBool::new(false);
static WHEEL_DELTA: AtomicI32 = AtomicI32::new(0);
static CANCEL_RECT: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);
static CARD_RECT: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);

fn cursor_in(rect: &Mutex<Option<(i32, i32, i32, i32)>>) -> bool {
    let bounds = match rect.lock() {
        Ok(guard) => *guard,
        Err(_) => return false,
    };
    let Some((rx, ry, rw, rh)) = bounds else {
        return false;
    };
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return false;
        }
        pt.x >= rx && pt.x < rx + rw && pt.y >= ry && pt.y < ry + rh
    }
}

const CLASS_NAME: PCWSTR = w!("YouKnowAsrNativeHud");

unsafe extern "system" fn hud_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN | WM_LBUTTONUP => {
            if cursor_in(&CANCEL_RECT) {
                CLICK_CANCEL.store(true, Ordering::SeqCst);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if cursor_in(&CARD_RECT) {
                let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
                WHEEL_DELTA.fetch_add(delta, Ordering::SeqCst);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn take_cancel_click() -> bool {
    CLICK_CANCEL.swap(false, Ordering::SeqCst)
}

pub fn take_wheel_delta() -> f32 {
    WHEEL_DELTA.swap(0, Ordering::SeqCst) as f32 / 120.0
}

pub struct MonitorRects {
    /// Work area (excludes taskbar) in physical pixels: (x, y, w, h).
    pub work: (i32, i32, i32, i32),
    /// Full monitor bounds in physical pixels: (x, y, w, h).
    pub full: (i32, i32, i32, i32),
    pub scale: f32,
}

pub fn primary_monitor() -> MonitorRects {
    unsafe {
        let hmon: HMONITOR = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut work = (0, 0, 1920, 1040);
        let mut full = (0, 0, 1920, 1080);
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            work = (
                info.rcWork.left,
                info.rcWork.top,
                info.rcWork.right - info.rcWork.left,
                info.rcWork.bottom - info.rcWork.top,
            );
            full = (
                info.rcMonitor.left,
                info.rcMonitor.top,
                info.rcMonitor.right - info.rcMonitor.left,
                info.rcMonitor.bottom - info.rcMonitor.top,
            );
        }
        let dpi = GetDpiForSystem();
        let scale = if dpi >= 48 { dpi as f32 / 96.0 } else { 1.0 };
        MonitorRects { work, full, scale }
    }
}

pub struct LayeredWindow {
    hwnd: HWND,
    mem_dc: HDC,
    bitmap: Option<HBITMAP>,
    bits: *mut u8,
    width: i32,
    height: i32,
    shown: bool,
    transparent: bool,
}

unsafe impl Send for LayeredWindow {}

impl LayeredWindow {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let hinstance = GetModuleHandleW(PCWSTR::null())
                .map(|m| HINSTANCE(m.0))
                .map_err(|e| format!("GetModuleHandleW: {e}"))?;
            let wc = WNDCLASSW {
                lpfnWndProc: Some(hud_wnd_proc),
                hInstance: hinstance,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: CLASS_NAME,
                ..Default::default()
            };
            RegisterClassW(&wc);
            let ex_style = WS_EX_LAYERED
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | WS_EX_TRANSPARENT;
            let hwnd = CreateWindowExW(
                ex_style,
                CLASS_NAME,
                w!("YouKnowASR HUD"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(hinstance),
                None,
            )
            .map_err(|e| format!("CreateWindowExW: {e}"))?;
            let mem_dc = CreateCompatibleDC(None);
            Ok(Self {
                hwnd,
                mem_dc,
                bitmap: None,
                bits: std::ptr::null_mut(),
                width: 0,
                height: 0,
                shown: false,
                transparent: true,
            })
        }
    }

    fn ensure_bitmap(&mut self, w: i32, h: i32) -> Result<(), String> {
        if self.width == w && self.height == h && !self.bits.is_null() {
            return Ok(());
        }
        unsafe {
            if let Some(old) = self.bitmap.take() {
                let _ = SelectObject(self.mem_dc, HGDIOBJ::default());
                let _ = DeleteObject(HGDIOBJ(old.0));
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                bmiColors: [RGBQUAD::default()],
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                Some(self.mem_dc),
                &info as *const BITMAPINFO,
                DIB_RGB_COLORS,
                &mut bits,
                None,
                0,
            )
            .map_err(|e| format!("CreateDIBSection: {e}"))?;
            SelectObject(self.mem_dc, HGDIOBJ(bitmap.0));
            self.bitmap = Some(bitmap);
            self.bits = bits as *mut u8;
            self.width = w;
            self.height = h;
        }
        Ok(())
    }

    /// Copies the canvas into the layered window and positions it (physical pixels).
    pub fn present(
        &mut self,
        canvas: &Canvas,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        show: bool,
    ) -> Result<(), String> {
        if w <= 0 || h <= 0 {
            return Ok(());
        }
        self.ensure_bitmap(w, h)?;
        let expected = (w as usize) * (h as usize) * 4;
        if canvas.px.len() >= expected && !self.bits.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(canvas.px.as_ptr(), self.bits, expected);
            }
        }
        unsafe {
            let screen_dc = GetDC(None);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let dst = POINT { x, y };
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let res = UpdateLayeredWindow(
                self.hwnd,
                Some(screen_dc),
                Some(&dst),
                Some(&size),
                Some(self.mem_dc),
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            ReleaseDC(None, screen_dc);
            if let Err(e) = res {
                return Err(format!("UpdateLayeredWindow: {e}"));
            }
            if show && !self.shown {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.shown = true;
            }
        }
        Ok(())
    }

    pub fn hide(&mut self) {
        if self.shown {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.shown = false;
        }
    }

    pub fn pump_messages(&self) {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    pub fn set_cancel_rect(&self, rect: Option<(i32, i32, i32, i32)>) {
        if let Ok(mut guard) = CANCEL_RECT.lock() {
            *guard = rect;
        }
    }

    /// Toggles click-through so only the interactive rect accepts the mouse.
    pub fn set_hit_test_rect(&mut self, rect: Option<(i32, i32, i32, i32)>) {
        if let Ok(mut guard) = CARD_RECT.lock() {
            *guard = rect;
        }
        if rect.is_none() {
            if let Ok(mut guard) = CANCEL_RECT.lock() {
                *guard = None;
            }
        }
        let mut over = false;
        if let Some((rx, ry, rw, rh)) = rect {
            unsafe {
                let mut pt = POINT::default();
                if GetCursorPos(&mut pt).is_ok() {
                    over = pt.x >= rx && pt.x < rx + rw && pt.y >= ry && pt.y < ry + rh;
                }
            }
        }
        let want_transparent = !over;
        if want_transparent != self.transparent {
            unsafe {
                let current = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                let mut style = WINDOW_EX_STYLE(current as u32);
                if want_transparent {
                    style |= WS_EX_TRANSPARENT;
                } else {
                    style = WINDOW_EX_STYLE(style.0 & !WS_EX_TRANSPARENT.0);
                }
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, style.0 as isize);
            }
            self.transparent = want_transparent;
        }
    }

    pub fn window_rect(&self) -> (i32, i32, i32, i32) {
        unsafe {
            let mut rect = RECT::default();
            if windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &mut rect).is_ok()
            {
                (
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                )
            } else {
                (0, 0, 0, 0)
            }
        }
    }
}

impl Drop for LayeredWindow {
    fn drop(&mut self) {
        unsafe {
            if let Some(bitmap) = self.bitmap.take() {
                let _ = SelectObject(self.mem_dc, HGDIOBJ::default());
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
            }
            let _ = DeleteDC(self.mem_dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
