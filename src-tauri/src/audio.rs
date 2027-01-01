use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use youknowasr_core::audio::AudioNormalizer;

pub fn list_input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };
    devices.filter_map(|d| d.name().ok()).collect()
}

pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };
    devices.filter_map(|d| d.name().ok()).collect()
}

pub fn find_output_device(host: &cpal::Host, name: Option<&str>) -> Option<cpal::Device> {
    let target = name.map(str::trim).filter(|n| !n.is_empty());
    if let Some(target) = target {
        if let Ok(devices) = host.output_devices() {
            if let Some(device) = devices
                .into_iter()
                .find(|d| d.name().ok().as_deref() == Some(target))
            {
                return Some(device);
            }
        }
    }
    host.default_output_device()
}

pub struct CaptureHandle {
    _stream: Stream,
}

/// Start capturing microphone audio, normalizing to 16 kHz mono f32 chunks sent on `tx`.
pub fn start_capture(
    device_name: Option<&str>,
    tx: SyncSender<Vec<f32>>,
) -> Result<CaptureHandle, String> {
    let host = cpal::default_host();
    let device = match device_name.filter(|n| !n.trim().is_empty()) {
        Some(target) => host
            .input_devices()
            .map_err(|e| format!("enumerate microphones: {e}"))?
            .find(|d| d.name().ok().as_deref() == Some(target))
            .ok_or_else(|| format!("microphone not found: {target}"))?,
        None => host
            .default_input_device()
            .ok_or_else(|| "no default microphone detected".to_string())?,
    };

    let supported = device
        .default_input_config()
        .map_err(|e| format!("microphone config: {e}"))?;
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let rate = config.sample_rate.0;
    let channels = config.channels as usize;

    // Pick a supported AudioNormalizer rate/channel count when possible.
    let supported_rate = matches!(rate, 16_000 | 44_100 | 48_000);
    let norm_rate = if supported_rate {
        rate
    } else {
        return Err(format!(
            "unsupported microphone sample rate {rate} Hz (need 16, 44.1, or 48 kHz)"
        ));
    };
    let norm_channels = if matches!(channels, 1 | 2) {
        channels
    } else {
        channels.max(1)
    };
    let use_direct_normalizer = supported_rate && matches!(norm_channels, 1 | 2);
    let normalizer = Arc::new(Mutex::new(if use_direct_normalizer {
        Some(AudioNormalizer::new(norm_rate, norm_channels).map_err(|e| e.to_string())?)
    } else {
        None
    }));

    let err_fn = |err| {
        eprintln!("YouKnowASR audio stream error: {err}");
    };

    let stream = match sample_format {
        SampleFormat::F32 => {
            let norm = Arc::clone(&normalizer);
            let tx_cb = tx.clone();
            let mut accum = Vec::<f32>::with_capacity(4096);
            device.build_input_stream(
                &config,
                move |data: &[f32], _| {
                    push_f32_callback(data, channels, norm_rate, &norm, &mut accum, &tx_cb);
                },
                err_fn,
                None,
            )
        }
        SampleFormat::I16 => {
            let norm = Arc::clone(&normalizer);
            let tx_cb = tx.clone();
            let mut accum = Vec::<f32>::with_capacity(4096);
            device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    let f32_buf: Vec<f32> = data
                        .iter()
                        .map(|s| (*s as f32 / 32768.0).clamp(-1.0, 1.0))
                        .collect();
                    push_f32_callback(&f32_buf, channels, norm_rate, &norm, &mut accum, &tx_cb);
                },
                err_fn,
                None,
            )
        }
        SampleFormat::U16 => {
            let norm = Arc::clone(&normalizer);
            let tx_cb = tx.clone();
            let mut accum = Vec::<f32>::with_capacity(4096);
            device.build_input_stream(
                &config,
                move |data: &[u16], _| {
                    let f32_buf: Vec<f32> = data
                        .iter()
                        .map(|s| ((*s as f32 - 32768.0) / 32768.0).clamp(-1.0, 1.0))
                        .collect();
                    push_f32_callback(&f32_buf, channels, norm_rate, &norm, &mut accum, &tx_cb);
                },
                err_fn,
                None,
            )
        }
        other => return Err(format!("unsupported sample format: {other:?}")),
    }
    .map_err(|e| format!("open microphone stream: {e}"))?;

    stream
        .play()
        .map_err(|e| format!("start microphone stream: {e}"))?;

    Ok(CaptureHandle { _stream: stream })
}

fn push_f32_callback(
    raw: &[f32],
    channels: usize,
    rate: u32,
    normalizer: &Arc<Mutex<Option<AudioNormalizer>>>,
    accum: &mut Vec<f32>,
    tx: &SyncSender<Vec<f32>>,
) {
    let chunk_16k = if let Ok(mut guard) = normalizer.lock() {
        if let Some(norm) = guard.as_mut() {
            let clamped: Vec<f32> = raw.iter().map(|s| s.clamp(-1.0, 1.0)).collect();
            let max_chunk = rate as usize * channels;
            let mut out = Vec::new();
            for part in clamped.chunks(max_chunk.max(channels)) {
                if let Ok(converted) = norm.push_f32(part) {
                    out.extend(converted);
                }
            }
            out
        } else {
            // Downmix >2 channels to mono by averaging frames, then simple linear step.
            let frames = raw.len() / channels.max(1);
            let mono: Vec<f32> = (0..frames)
                .map(|i| {
                    let sum: f32 = (0..channels).map(|c| raw[i * channels + c]).sum();
                    (sum / channels as f32).clamp(-1.0, 1.0)
                })
                .collect();
            if rate == 16_000 {
                mono
            } else {
                let ratio = rate as f64 / 16_000.0;
                let out_len = ((mono.len() as f64) / ratio) as usize;
                (0..out_len)
                    .map(|i| {
                        let idx = (i as f64 * ratio) as usize;
                        mono.get(idx).copied().unwrap_or(0.0)
                    })
                    .collect()
            }
        }
    } else {
        return;
    };

    accum.extend(chunk_16k);
    while accum.len() >= 1_600 {
        let piece: Vec<f32> = accum.drain(..1_600).collect();
        let _ = tx.try_send(piece);
    }
}

struct PlaybackCursor {
    pos: f64,
    done: bool,
    paused: bool,
}

/// Shared playback position for one history recording. The audio callback
/// advances the cursor; the UI can seek it while playing.
#[derive(Clone)]
pub struct PlaybackControl {
    cursor: Arc<Mutex<PlaybackCursor>>,
    total_samples: usize,
}

impl PlaybackControl {
    pub fn new(total_samples: usize, start_ms: u64) -> Self {
        let start_pos = (start_ms as f64 * 16.0).min(total_samples as f64);
        let cursor = Arc::new(Mutex::new(PlaybackCursor {
            pos: start_pos,
            done: total_samples == 0 || start_pos >= total_samples as f64,
            paused: false,
        }));
        Self {
            cursor,
            total_samples,
        }
    }

    pub fn duration_ms(&self) -> u64 {
        (self.total_samples as u64)
            .saturating_mul(1000)
            / 16_000
    }

    pub fn position_ms(&self) -> u64 {
        let pos = self
            .cursor
            .lock()
            .map(|c| c.pos.max(0.0).min(self.total_samples as f64))
            .unwrap_or(0.0);
        ((pos as u64).saturating_mul(1000) / 16_000).min(self.duration_ms())
    }

    pub fn seek_ms(&self, ms: u64) {
        if let Ok(mut cursor) = self.cursor.lock() {
            let target = (ms as f64 * 16.0).min(self.total_samples as f64);
            cursor.pos = target;
            cursor.done = target >= self.total_samples as f64;
        }
    }

    pub fn set_paused(&self, paused: bool) {
        if let Ok(mut cursor) = self.cursor.lock() {
            cursor.paused = paused;
        }
    }

    pub fn is_paused(&self) -> bool {
        self.cursor.lock().map(|c| c.paused).unwrap_or(false)
    }

    pub fn is_done(&self) -> bool {
        self.cursor.lock().map(|c| c.done).unwrap_or(true)
    }
}

fn render_block(
    frames: usize,
    channels: usize,
    ratio: f64,
    samples: &[f32],
    cursor: &Arc<Mutex<PlaybackCursor>>,
    stop: &Arc<AtomicBool>,
    mut write: impl FnMut(usize, f32),
) {
    let Ok(mut cursor) = cursor.lock() else {
        for i in 0..frames * channels {
            write(i, 0.0);
        }
        return;
    };
    if stop.load(Ordering::Relaxed) || cursor.paused {
        for i in 0..frames * channels {
            write(i, 0.0);
        }
        return;
    }
    for f in 0..frames {
        let sample = if cursor.done {
            0.0
        } else {
            let idx = cursor.pos.floor() as usize;
            let value = if idx >= samples.len() {
                cursor.done = true;
                0.0
            } else {
                let frac = (cursor.pos - idx as f64) as f32;
                let a = samples[idx];
                let b = samples.get(idx + 1).copied().unwrap_or(0.0);
                a + (b - a) * frac
            };
            cursor.pos += ratio;
            if cursor.pos >= samples.len() as f64 {
                cursor.done = true;
            }
            value
        };
        for c in 0..channels {
            write(f * channels + c, sample);
        }
    }
}

/// Plays 16 kHz mono samples through the default output device on a dedicated
/// thread. Returns once the stream is running; `on_progress` receives
/// `(position_ms, duration_ms)` while playing and `on_done` fires when playback
/// finishes or is stopped.
pub fn play_mono_16k(
    samples: Vec<f32>,
    output_device: Option<String>,
    stop: Arc<AtomicBool>,
    control: PlaybackControl,
    on_progress: Box<dyn FnMut(u64, u64) + Send + 'static>,
    on_done: Box<dyn FnOnce() + Send + 'static>,
) -> Result<(), String> {
    let (setup_tx, setup_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let duration_ms = control.duration_ms();
    let cursor = Arc::clone(&control.cursor);
    std::thread::Builder::new()
        .name("youknowasr-playback".into())
        .spawn(move || {
            let mut on_progress = on_progress;
            let host = cpal::default_host();
            let Some(device) = find_output_device(&host, output_device.as_deref()) else {
                let _ = setup_tx.send(Err("no audio output device".into()));
                return;
            };
            let supported = match device.default_output_config() {
                Ok(config) => config,
                Err(err) => {
                    let _ = setup_tx.send(Err(format!("audio output config: {err}")));
                    return;
                }
            };
            let sample_format = supported.sample_format();
            let config: StreamConfig = supported.into();
            let out_rate = config.sample_rate.0.max(1);
            let channels = config.channels.max(1) as usize;
            let ratio = 16_000.0f64 / out_rate as f64;
            let samples = Arc::new(samples);
            let err_fn = |err| eprintln!("YouKnowASR playback stream error: {err}");

            let stream_res: Result<Stream, cpal::BuildStreamError> = match sample_format {
                SampleFormat::F32 => {
                    let samples = Arc::clone(&samples);
                    let cursor = Arc::clone(&cursor);
                    let stop = Arc::clone(&stop);
                    device.build_output_stream(
                        &config,
                        move |data: &mut [f32], _| {
                            render_block(
                                data.len() / channels,
                                channels,
                                ratio,
                                &samples,
                                &cursor,
                                &stop,
                                |i, s| data[i] = s,
                            );
                        },
                        err_fn,
                        None,
                    )
                }
                SampleFormat::I16 => {
                    let samples = Arc::clone(&samples);
                    let cursor = Arc::clone(&cursor);
                    let stop = Arc::clone(&stop);
                    device.build_output_stream(
                        &config,
                        move |data: &mut [i16], _| {
                            render_block(
                                data.len() / channels,
                                channels,
                                ratio,
                                &samples,
                                &cursor,
                                &stop,
                                |i, s| data[i] = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16,
                            );
                        },
                        err_fn,
                        None,
                    )
                }
                SampleFormat::U16 => {
                    let samples = Arc::clone(&samples);
                    let cursor = Arc::clone(&cursor);
                    let stop = Arc::clone(&stop);
                    device.build_output_stream(
                        &config,
                        move |data: &mut [u16], _| {
                            render_block(
                                data.len() / channels,
                                channels,
                                ratio,
                                &samples,
                                &cursor,
                                &stop,
                                |i, s| {
                                    data[i] = ((s.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32)
                                        as u16
                                },
                            );
                        },
                        err_fn,
                        None,
                    )
                }
                other => {
                    let _ = setup_tx.send(Err(format!("unsupported output format: {other:?}")));
                    return;
                }
            };
            let stream = match stream_res {
                Ok(stream) => stream,
                Err(err) => {
                    let _ = setup_tx.send(Err(format!("open output stream: {err}")));
                    return;
                }
            };
            if let Err(err) = stream.play() {
                let _ = setup_tx.send(Err(format!("start output stream: {err}")));
                return;
            }
            let _ = setup_tx.send(Ok(()));
            loop {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let (done, paused, pos) = cursor
                    .lock()
                    .map(|c| (c.done, c.paused, c.pos))
                    .unwrap_or((true, false, 0.0));
                if done {
                    break;
                }
                if paused {
                    std::thread::sleep(Duration::from_millis(25));
                    continue;
                }
                let position_ms = ((pos.max(0.0) as u64).saturating_mul(1000) / 16_000)
                    .min(duration_ms);
                on_progress(position_ms, duration_ms);
                std::thread::sleep(Duration::from_millis(40));
            }
            drop(stream);
            on_done();
        })
        .map_err(|e| format!("spawn playback thread: {e}"))?;
    setup_rx
        .recv_timeout(Duration::from_secs(4))
        .map_err(|_| "audio output timed out".to_string())??;
    Ok(())
}

/// Decode a WAV file into 16 kHz mono f32 samples using `AudioNormalizer`.
pub fn load_wav_16k_mono(path: &Path) -> Result<Vec<f32>, String> {
    let mut reader = hound::WavReader::open(path).map_err(|e| format!("open WAV: {e}"))?;
    let spec = reader.spec();
    let channels = spec.channels as usize;
    let rate = spec.sample_rate;
    let samples_f32: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|r| r.map(|s| s.clamp(-1.0, 1.0)).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?,
        hound::SampleFormat::Int => {
            let max_val = (1i64 << (spec.bits_per_sample.saturating_sub(1))) as f32;
            reader
                .samples::<i32>()
                .map(|r| {
                    r.map(|s| (s as f32 / max_val).clamp(-1.0, 1.0))
                        .map_err(|e| e.to_string())
                })
                .collect::<Result<Vec<_>, _>>()?
        }
    };

    if matches!(rate, 16_000 | 44_100 | 48_000) && matches!(channels, 1 | 2) {
        let mut norm = AudioNormalizer::new(rate, channels).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for part in samples_f32.chunks(rate as usize * channels) {
            out.extend(norm.push_f32(part).map_err(|e| e.to_string())?);
        }
        return Ok(out);
    }

    // Generic fallback for other WAV sample rates (e.g., 8 kHz, 22.05 kHz, 24 kHz, 32 kHz).
    let frames = samples_f32.len() / channels.max(1);
    let mono: Vec<f32> = (0..frames)
        .map(|i| {
            let sum: f32 = (0..channels).map(|c| samples_f32[i * channels + c]).sum();
            (sum / channels as f32).clamp(-1.0, 1.0)
        })
        .collect();
    if rate == 16_000 {
        return Ok(mono);
    }
    let ratio = rate as f64 / 16_000.0;
    let out_len = ((mono.len() as f64) / ratio).round() as usize;
    let mut resampled = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let a = mono.get(idx).copied().unwrap_or(0.0);
        let b = mono.get(idx + 1).copied().unwrap_or(a);
        resampled.push(a + (b - a) * frac);
    }
    Ok(resampled)
}
