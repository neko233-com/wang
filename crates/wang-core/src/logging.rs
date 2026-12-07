//! Official structured logger for Wang.
//!
//! The API is intentionally close to SLF4J / Go `slog`: named levels, one
//! message plus structured fields, and a configurable rolling file sink. Log
//! output is line oriented so it can be shipped by a sidecar (Filebeat,
//! Vector, Fluent Bit) without parsing multi-line records.
//!
//! Native builds write both console and file. WebAssembly builds keep the same
//! API but only write through the host console; file configuration is rejected
//! with a clear diagnostic by the builtin layer.

use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::value::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Off,
}

impl Level {
    pub fn parse(text: &str) -> Option<Level> {
        Some(match text.to_ascii_lowercase().as_str() {
            "trace" => Level::Trace,
            "debug" => Level::Debug,
            "info" => Level::Info,
            "warn" | "warning" => Level::Warn,
            "error" => Level::Error,
            "off" => Level::Off,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Level::Trace => "TRACE",
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
            Level::Off => "OFF",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoggerConfig {
    pub path: Option<std::path::PathBuf>,
    pub level: Level,
    pub max_bytes: u64,
    pub max_files: usize,
    pub json: bool,
}

impl Default for LoggerConfig {
    fn default() -> Self {
        LoggerConfig {
            path: None,
            level: Level::Info,
            max_bytes: 10 * 1024 * 1024,
            max_files: 5,
            json: false,
        }
    }
}

struct LoggerState {
    config: LoggerConfig,
}

#[cfg(not(target_arch = "wasm32"))]
static FILE_LOCK: Mutex<()> = Mutex::new(());

fn state() -> &'static Mutex<LoggerState> {
    static STATE: OnceLock<Mutex<LoggerState>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(LoggerState {
            config: LoggerConfig::default(),
        })
    })
}

pub fn configure(
    path: Option<std::path::PathBuf>,
    level: Level,
    max_bytes: i64,
    max_files: i64,
    json: bool,
) -> Result<(), String> {
    let max_bytes = if max_bytes <= 0 {
        10 * 1024 * 1024
    } else {
        max_bytes as u64
    };
    let max_files = if max_files <= 0 {
        5
    } else {
        max_files as usize
    };
    let mut state = state().lock().map_err(|_| "log state poisoned".to_string())?;
    state.config = LoggerConfig {
        path,
        level,
        max_bytes,
        max_files,
        json,
    };
    Ok(())
}

pub fn set_level(level: Level) -> Result<(), String> {
    let mut state = state().lock().map_err(|_| "log state poisoned".to_string())?;
    state.config.level = level;
    Ok(())
}

pub fn set_json(json: bool) -> Result<(), String> {
    let mut state = state().lock().map_err(|_| "log state poisoned".to_string())?;
    state.config.json = json;
    Ok(())
}

pub fn level_name() -> String {
    state()
        .lock()
        .map(|state| state.config.level.name().to_string())
        .unwrap_or_else(|_| "OFF".to_string())
}

pub fn enabled(level: Level) -> bool {
    state()
        .lock()
        .map(|state| level >= state.config.level && state.config.level != Level::Off)
        .unwrap_or(false)
}

/// Format and persist one record. The caller decides which host stream gets the
/// console copy (`print` for info/debug, `eprint` for warn/error).
pub fn record(level: Level, message: &str, fields: Option<&Value>) -> Result<String, String> {
    let line = {
        let state = state().lock().map_err(|_| "log state poisoned".to_string())?;
        if state.config.level == Level::Off || level < state.config.level {
            return Ok(String::new());
        }
        let timestamp = timestamp_utc();
        let field_text = fields.map(fields_text).unwrap_or_default();
        if state.config.json {
            let mut object = serde_json::Map::new();
            object.insert("time".to_string(), serde_json::Value::String(timestamp));
            object.insert(
                "level".to_string(),
                serde_json::Value::String(level.name().to_string()),
            );
            object.insert(
                "message".to_string(),
                serde_json::Value::String(message.to_string()),
            );
            if let Some(fields) = fields {
                object.insert("fields".to_string(), value_to_json(fields));
            }
            let mut text = serde_json::to_string(&object)
                .map_err(|e| format!("cannot encode log record: {}", e))?;
            text.push('\n');
            text
        } else if field_text.is_empty() {
            format!("{} {:<5} {}\n", timestamp, level.name(), message)
        } else {
            format!(
                "{} {:<5} {} {}\n",
                timestamp,
                level.name(),
                message,
                field_text
            )
        }
    };

    let path = {
        let state = state().lock().map_err(|_| "log state poisoned".to_string())?;
        state.config.path.clone()
    };
    if let Some(path) = path {
        append_rolling(&path, &line)?;
    }
    Ok(line)
}

fn fields_text(fields: &Value) -> String {
    match fields {
        Value::Json(json) => {
            let json = json.borrow();
            if let serde_json::Value::Object(object) = &*json {
                object
                    .iter()
                    .map(|(key, value)| format!("{}={}", key, compact_json(value)))
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                format!("fields={}", compact_json(&json))
            }
        }
        other => format!("fields={}", other.display()),
    }
}

fn compact_json(value: &serde_json::Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".to_string())
}

fn value_to_json(value: &Value) -> serde_json::Value {
    match value {
        Value::Json(json) => json.borrow().clone(),
        other => serde_json::Value::String(other.display()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn append_rolling(path: &std::path::Path, line: &str) -> Result<(), String> {
    use std::io::Write;

    // Serialize rotate + append across threads; otherwise two writers can
    // interleave rotation and corrupt the active file.
    let _file_guard = FILE_LOCK
        .lock()
        .map_err(|_| "log file lock poisoned".to_string())?;

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create log directory {}: {}", parent.display(), e))?;
        }
    }
    let max_bytes = state()
        .lock()
        .map(|state| state.config.max_bytes)
        .unwrap_or(10 * 1024 * 1024);
    let max_files = state()
        .lock()
        .map(|state| state.config.max_files)
        .unwrap_or(5);
    let current = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if current > 0 && current + line.len() as u64 > max_bytes {
        rotate(path, max_files)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("cannot open log file {}: {}", path.display(), e))?;
    file.write_all(line.as_bytes())
        .map_err(|e| format!("cannot write log file {}: {}", path.display(), e))?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn rotate(path: &std::path::Path, max_files: usize) -> Result<(), String> {
    let max_files = max_files.max(1);
    let oldest = numbered(path, max_files);
    if oldest.exists() {
        std::fs::remove_file(&oldest)
            .map_err(|e| format!("cannot remove old log {}: {}", oldest.display(), e))?;
    }
    for index in (1..max_files).rev() {
        let from = numbered(path, index);
        if from.exists() {
            let to = numbered(path, index + 1);
            std::fs::rename(&from, &to).map_err(|e| {
                format!(
                    "cannot rotate log {} -> {}: {}",
                    from.display(),
                    to.display(),
                    e
                )
            })?;
        }
    }
    let first = numbered(path, 1);
    if path.exists() {
        std::fs::rename(path, &first)
            .map_err(|e| format!("cannot rotate log {}: {}", path.display(), e))?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn numbered(path: &std::path::Path, index: usize) -> std::path::PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(format!(".{}", index));
    std::path::PathBuf::from(value)
}

#[cfg(target_arch = "wasm32")]
fn append_rolling(_path: &std::path::Path, _line: &str) -> Result<(), String> {
    Err("log file sink is not available in the WebAssembly runtime".to_string())
}

/// UTC timestamp without pulling a calendar dependency into the runtime.
fn timestamp_utc() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = now.as_secs() as i64;
    let millis = now.subsec_millis();
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = day_seconds / 3_600;
    let minute = (day_seconds % 3_600) / 60;
    let second = day_seconds % 60;
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        year, month, day, hour, minute, second, millis
    )
}

/// Howard Hinnant's civil-from-days algorithm (proleptic Gregorian, UTC).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_is_iso_utc() {
        let text = timestamp_utc();
        assert_eq!(text.len(), 24);
        assert!(text.ends_with('Z'));
        assert_eq!(&text[4..5], "-");
        assert_eq!(&text[10..11], "T");
    }

    #[test]
    fn levels_are_ordered_and_parse() {
        assert!(Level::Error > Level::Warn);
        assert!(Level::Warn > Level::Info);
        assert_eq!(Level::parse("warning"), Some(Level::Warn));
        assert_eq!(Level::parse("nope"), None);
    }

    #[test]
    fn civil_epoch_is_1970_01_01() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
    }
}
