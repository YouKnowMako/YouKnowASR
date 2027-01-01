use crate::settings::{data_dir, write_json_atomic};
use youknowasr_core::recognition::TimedWord;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const AUDIO_SAMPLE_RATE: u32 = 16_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: u64,
    pub timestamp_ms: u64,
    pub language: String,
    pub source: String,
    pub text: String,
    #[serde(default)]
    pub audio_file: Option<String>,
    #[serde(default)]
    pub audio_ms: Option<u64>,
    #[serde(default)]
    pub words: Vec<TimedWord>,
}

fn history_path() -> PathBuf {
    data_dir().join("history.json")
}

fn audio_dir() -> PathBuf {
    data_dir().join("history-audio")
}

fn audio_path_for(id: u64) -> PathBuf {
    audio_dir().join(format!("{id}.wav"))
}

/// Drops entries (and their recordings) outside the retention window and
/// beyond the history limit.
pub fn prune_history(retention: &str, limit: usize) {
    let max_age_ms: Option<u64> = match retention {
        "days3" | "day" => Some(3 * 24 * 60 * 60 * 1000),
        "weeks2" | "week" => Some(14 * 24 * 60 * 60 * 1000),
        "months3" | "month" => Some(90 * 24 * 60 * 60 * 1000),
        _ => None,
    };
    let mut entries = load_history();
    let before = entries.len();
    let mut removed = Vec::new();
    if let Some(max_age_ms) = max_age_ms {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let cutoff = now_ms.saturating_sub(max_age_ms);
        entries.retain(|entry| {
            if entry.timestamp_ms >= cutoff {
                true
            } else {
                removed.push(entry.clone());
                false
            }
        });
    }
    let limit = limit.max(1);
    while entries.len() > limit {
        if let Some(dropped) = entries.pop() {
            removed.push(dropped);
        }
    }
    if entries.len() != before {
        for entry in &removed {
            remove_audio(entry);
        }
        let _ = write_json_atomic(&history_path(), &entries);
    }
}

pub fn load_history() -> Vec<HistoryEntry> {
    let Ok(raw) = fs::read_to_string(history_path()) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

/// Writes mono 16 kHz PCM16 WAV for a recording and returns its duration.
fn write_audio(id: u64, samples: &[f32]) -> Result<u64, String> {
    let dir = audio_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("create history audio dir: {e}"))?;
    let path = audio_path_for(id);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: AUDIO_SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec)
        .map_err(|e| format!("create history audio: {e}"))?;
    for &sample in samples {
        let clamped = if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let pcm = (clamped * i16::MAX as f32).round() as i16;
        writer
            .write_sample(pcm)
            .map_err(|e| format!("write history audio: {e}"))?;
    }
    writer
        .finalize()
        .map_err(|e| format!("finish history audio: {e}"))?;
    Ok(((samples.len() as u64) * 1000) / u64::from(AUDIO_SAMPLE_RATE))
}

fn remove_audio(entry: &HistoryEntry) {
    if entry.audio_file.is_some() {
        let _ = fs::remove_file(audio_path_for(entry.id));
    }
}

/// Saves a transcript (and, when `audio` is given, its recording) to history.
pub fn append_history(
    enabled: bool,
    retention: &str,
    limit: usize,
    language: &str,
    source: &str,
    text: &str,
    words: &[TimedWord],
    audio: Option<&[f32]>,
) -> Result<(), String> {
    if !enabled || text.trim().is_empty() {
        return Ok(());
    }
    prune_history(retention, limit);
    let mut entries = load_history();
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let next_id = entries.first().map(|e| e.id + 1).unwrap_or(1);
    let mut audio_file = None;
    let mut audio_ms = None;
    if let Some(samples) = audio.filter(|samples| samples.len() > AUDIO_SAMPLE_RATE as usize / 4) {
        match write_audio(next_id, samples) {
            Ok(ms) => {
                audio_file = Some(format!("history-audio/{next_id}.wav"));
                audio_ms = Some(ms);
            }
            Err(err) => eprintln!("YouKnowASR history audio skipped: {err}"),
        }
    }
    entries.insert(
        0,
        HistoryEntry {
            id: next_id,
            timestamp_ms: now_ms,
            language: language.to_string(),
            source: source.to_string(),
            text: text.to_string(),
            audio_file,
            audio_ms,
            words: words.to_vec(),
        },
    );
    let limit = limit.max(1);
    while entries.len() > limit {
        if let Some(dropped) = entries.pop() {
            remove_audio(&dropped);
        }
    }
    write_json_atomic(&history_path(), &entries)
}

/// Removes one history entry and its saved recording.
pub fn delete_entry(id: u64) -> Result<(), String> {
    let mut entries = load_history();
    let before = entries.len();
    if let Some(pos) = entries.iter().position(|e| e.id == id) {
        let removed = entries.remove(pos);
        remove_audio(&removed);
    }
    if entries.len() != before {
        write_json_atomic(&history_path(), &entries)?;
    }
    Ok(())
}

pub fn clear_history() -> Result<(), String> {
    let path = history_path();
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("remove history: {e}"))?;
    }
    if audio_dir().exists() {
        fs::remove_dir_all(audio_dir()).map_err(|e| format!("remove history audio: {e}"))?;
    }
    Ok(())
}

/// Decodes a history entry's saved recording into mono f32 samples.
pub fn read_audio_samples(id: u64) -> Result<Vec<f32>, String> {
    let bytes = read_audio(id)?;
    let cursor = std::io::Cursor::new(bytes);
    let mut reader = hound::WavReader::new(cursor).map_err(|e| format!("read WAV: {e}"))?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let samples: Vec<f32> = match spec.sample_format {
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
    if channels <= 1 {
        Ok(samples)
    } else {
        Ok(samples
            .chunks(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect())
    }
}

/// Returns the WAV bytes of a history entry's saved recording.
pub fn read_audio(id: u64) -> Result<Vec<u8>, String> {
    let entries = load_history();
    let entry = entries
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| "history entry not found".to_string())?;
    if entry.audio_file.is_none() {
        return Err("This entry has no saved recording.".into());
    }
    fs::read(audio_path_for(id)).map_err(|e| format!("read history audio: {e}"))
}


/// Approximates per-word timings for a streaming dictation when the worker
/// did not provide word timestamps, spreading words across the recording.
pub fn approximate_words(text: &str, duration_ms: u64) -> Vec<TimedWord> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let total_weight: usize = tokens
        .iter()
        .map(|t| t.chars().filter(|c| c.is_alphanumeric()).count().max(1))
        .sum();
    let total_ms = duration_ms.max(tokens.len() as u64 * 180);
    let mut out = Vec::with_capacity(tokens.len());
    let mut cursor = 0.0_f64;
    for (i, token) in tokens.iter().enumerate() {
        let weight = token.chars().filter(|c| c.is_alphanumeric()).count().max(1);
        let span = total_ms as f64 * weight as f64 / total_weight as f64;
        let start = cursor.round() as u64;
        let end = if i + 1 == tokens.len() {
            total_ms
        } else {
            (cursor + span).round() as u64
        };
        out.push(TimedWord {
            text: (*token).to_string(),
            start_ms: start.min(total_ms),
            end_ms: end.min(total_ms).max(start),
            join: false,
        });
        cursor += span;
    }
    out
}
