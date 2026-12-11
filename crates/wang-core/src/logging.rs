//! Official structured logger for Wang.
//!
//! The API is close to SLF4J / Go `slog`: named levels, a `{}` placeholder
//! message, optional structured fields, and a configurable rolling file sink.
//! Log output is line oriented so it can be shipped by a sidecar (Filebeat,
//! Vector, Fluent Bit) without parsing multi-line records.
//!
//! Two renderings are supported:
//!
//! - `pattern`: logback-style layout, default `%d %-5level [%logger] %msg%n`.
//! - `json`: one JSON object per line with the fixed field set
//!   `timestamp` / `level` / `logger` / `message` / `fields` / `stack` /
//!   `code` / `span`.
//!
//! The timestamp source is injectable (`set_clock`) so tests pin a fixed
//! clock and produce byte-identical output across repeated runs and across
//! the interpreter / native AOT / wang2cpp backends.

use std::sync::Mutex;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Pattern,
    Json,
}

impl Format {
    pub fn parse(text: &str) -> Option<Format> {
        Some(match text.to_ascii_lowercase().as_str() {
            "pattern" | "text" => Format::Pattern,
            "json" => Format::Json,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appender {
    Console,
    File,
    Both,
}

impl Appender {
    pub fn parse(text: &str) -> Option<Appender> {
        Some(match text.to_ascii_lowercase().as_str() {
            "console" => Appender::Console,
            "file" => Appender::File,
            "both" => Appender::Both,
            _ => return None,
        })
    }

    fn to_console(self) -> bool {
        matches!(self, Appender::Console | Appender::Both)
    }

    fn to_file(self) -> bool {
        matches!(self, Appender::File | Appender::Both)
    }
}

#[derive(Debug, Clone)]
pub struct LoggerConfig {
    pub path: Option<std::path::PathBuf>,
    pub level: Level,
    pub max_bytes: u64,
    pub max_files: usize,
    /// Rotate after this many written lines; `0` disables count-based rolling.
    pub max_lines: u64,
    pub format: Format,
    pub appender: Appender,
    pub logger: String,
    /// Fixed clock in epoch milliseconds. `None` reads the host clock.
    pub clock_ms: Option<i64>,
    /// Lines written to the active file since the last rotation.
    pub lines: u64,
}

impl Default for LoggerConfig {
    fn default() -> Self {
        LoggerConfig {
            path: None,
            level: Level::Info,
            max_bytes: 10 * 1024 * 1024,
            max_files: 7,
            max_lines: 0,
            format: Format::Pattern,
            appender: Appender::Both,
            logger: "app".to_string(),
            clock_ms: None,
            lines: 0,
        }
    }
}

struct LoggerState {
    config: LoggerConfig,
}

#[cfg(not(target_arch = "wasm32"))]
static FILE_LOCK: Mutex<()> = Mutex::new(());

// The logger config is thread-local so concurrently running test cases (and
// worker threads) do not share one mutable sink policy. Production threads
// that never call `configure` fall back to the default config; file writes are
// still serialized by `FILE_LOCK`.
thread_local! {
    static STATE: std::cell::RefCell<LoggerState> =
        std::cell::RefCell::new(LoggerState {
            config: LoggerConfig::default(),
        });
}

fn with_config<F, R>(f: F) -> R
where
    F: FnOnce(&mut LoggerConfig) -> R,
{
    STATE.with(|cell| f(&mut cell.borrow_mut().config))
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
    let max_files = if max_files <= 0 { 7 } else { max_files as usize };
    with_config(|config| {
        let preserved = config.clone();
        *config = LoggerConfig {
            path,
            level,
            max_bytes,
            max_files,
            format: if json { Format::Json } else { Format::Pattern },
            // Appender, logger name, count-based rolling policy and the injected
            // test clock survive a `configure` call; only the core sink policy
            // (path / level / size / retention) is replaced.
            appender: preserved.appender,
            logger: preserved.logger,
            max_lines: preserved.max_lines,
            clock_ms: preserved.clock_ms,
            lines: 0,
            ..Default::default()
        };
    });
    Ok(())
}

pub fn set_level(level: Level) -> Result<(), String> {
    with_config(|config| config.level = level);
    Ok(())
}

pub fn set_format(format: Format) -> Result<(), String> {
    with_config(|config| config.format = format);
    Ok(())
}

pub fn set_json(json: bool) -> Result<(), String> {
    set_format(if json { Format::Json } else { Format::Pattern })
}

pub fn set_appender(appender: Appender) -> Result<(), String> {
    with_config(|config| config.appender = appender);
    Ok(())
}

pub fn set_logger(name: String) -> Result<(), String> {
    with_config(|config| config.logger = name);
    Ok(())
}

pub fn set_max_lines(max_lines: i64) -> Result<(), String> {
    with_config(|config| config.max_lines = max_lines.max(0) as u64);
    Ok(())
}

/// Pin the clock to a fixed epoch-millisecond value. `None` restores the host
/// clock. Tests call this before producing logs so timestamps are stable.
pub fn set_clock(ms: Option<i64>) -> Result<(), String> {
    with_config(|config| config.clock_ms = ms);
    Ok(())
}

pub fn level_name() -> String {
    with_config(|config| config.level.name().to_string())
}

pub fn enabled(level: Level) -> bool {
    with_config(|config| level >= config.level && config.level != Level::Off)
}

/// Whether the active appender also mirrors records to the console.
pub fn console_enabled() -> bool {
    with_config(|config| config.appender.to_console())
}

/// Substitute `{}` placeholders with the display form of each argument.
///
/// The placeholder count MUST equal the argument count; a mismatch is a
/// runtime error instead of silently leaving `{}` in the message.
pub fn format_message(template: &str, args: &[Value]) -> Result<String, String> {
    let placeholders = template.matches("{}").count();
    if placeholders != args.len() {
        return Err(format!(
            "log message has {} placeholder(s) `{{}}` but {} argument(s)",
            placeholders,
            args.len()
        ));
    }
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    let mut index = 0;
    while let Some(pos) = rest.find("{}") {
        out.push_str(&rest[..pos]);
        out.push_str(&args[index].display());
        index += 1;
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Format and persist one record. The caller decides which host stream gets the
/// console copy (`print` for info/debug, `eprint` for warn/error).
pub fn record(level: Level, message: &str, fields: Option<&Value>) -> Result<String, String> {
    let (line, file_path, appender, date) = with_config(|config| {
        if config.level == Level::Off || level < config.level {
            return (String::new(), None, config.appender, String::new());
        }
        let ms = now_ms(config);
        let (stamp, date) = stamp_parts(ms);
        let field_text = fields.map(fields_text).unwrap_or_default();
        let line = match config.format {
            Format::Json => render_json(
                &stamp,
                level.name(),
                &config.logger,
                message,
                fields,
            ),
            Format::Pattern => render_pattern(
                config.format_pattern(),
                &stamp,
                level.name(),
                &config.logger,
                message,
                &field_text,
            ),
        };
        (line, config.path.clone(), config.appender, date)
    });
    if line.is_empty() {
        return Ok(String::new());
    }

    if appender.to_file() {
        if let Some(path) = file_path {
            append_rolling(&path, &line, &date)?;
        }
    }
    Ok(line)
}

impl LoggerConfig {
    /// Default logback-style layout. Kept as a method so future builds can
    /// expose a configurable pattern without changing the public record API.
    fn format_pattern(&self) -> &str {
        "%d %-5level [%logger] %msg%n"
    }
}

fn now_ms(config: &LoggerConfig) -> i64 {
    config.clock_ms.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64
    })
}

/// Returns `(full ISO stamp, local UTC date `YYYY-MM-DD`)`.
fn stamp_parts(ms: i64) -> (String, String) {
    let ms = ms.max(0);
    let seconds = ms.div_euclid(1000);
    let millis = ms.rem_euclid(1000);
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = day_seconds / 3_600;
    let minute = (day_seconds % 3_600) / 60;
    let second = day_seconds % 60;
    let full = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        year, month, day, hour, minute, second, millis
    );
    let date = format!("{:04}-{:02}-{:02}", year, month, day);
    (full, date)
}

fn render_pattern(
    pattern: &str,
    stamp: &str,
    level: &str,
    logger: &str,
    message: &str,
    field_text: &str,
) -> String {
    let mut out = String::with_capacity(pattern.len() + message.len());
    let mut rest = pattern;
    while let Some(percent) = rest.find('%') {
        out.push_str(&rest[..percent]);
        let token = &rest[percent..];
        if let Some(width) = token.strip_prefix("%-5level") {
            out.push_str(&format!("{:<5}", level));
            rest = width;
        } else if let Some(rest2) = token.strip_prefix("%level") {
            out.push_str(level);
            rest = rest2;
        } else if let Some(rest2) = token.strip_prefix("%d") {
            out.push_str(stamp);
            rest = rest2;
        } else if let Some(rest2) = token.strip_prefix("%logger") {
            out.push_str(logger);
            rest = rest2;
        } else if let Some(rest2) = token.strip_prefix("%msg") {
            out.push_str(message);
            if !field_text.is_empty() {
                out.push(' ');
                out.push_str(field_text);
            }
            rest = rest2;
        } else if let Some(rest2) = token.strip_prefix("%n") {
            out.push('\n');
            rest = rest2;
        } else {
            out.push('%');
            rest = &token[1..];
        }
    }
    out.push_str(rest);
    out
}

fn json_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string())
}

fn render_json(
    stamp: &str,
    level: &str,
    logger: &str,
    message: &str,
    fields: Option<&Value>,
) -> String {
    let fields_json = match fields {
        Some(fields) => serde_json::to_string(&value_to_json(fields))
            .unwrap_or_else(|_| "null".to_string()),
        None => "null".to_string(),
    };
    let ordered: [(&str, String); 8] = [
        ("timestamp", json_string(stamp)),
        ("level", json_string(level)),
        ("logger", json_string(logger)),
        ("message", json_string(message)),
        ("fields", fields_json),
        ("stack", "null".to_string()),
        ("code", "null".to_string()),
        ("span", "null".to_string()),
    ];
    let mut body = String::new();
    for (key, value) in ordered {
        if !body.is_empty() {
            body.push(',');
        }
        body.push_str(&json_string(key));
        body.push(':');
        body.push_str(&value);
    }
    let mut text = format!("{{{}}}", body);
    text.push('\n');
    text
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
fn append_rolling(path: &std::path::Path, line: &str, date: &str) -> Result<(), String> {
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
    let (max_bytes, max_files, max_lines, lines) =
        with_config(|c| (c.max_bytes, c.max_files, c.max_lines, c.lines));
    let current = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let size_roll = current > 0 && current + line.len() as u64 > max_bytes;
    let count_roll = max_lines > 0 && lines >= max_lines;
    if size_roll || count_roll {
        rotate(path, max_files, date)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("cannot open log file {}: {}", path.display(), e))?;
    file.write_all(line.as_bytes())
        .map_err(|e| format!("cannot write log file {}: {}", path.display(), e))?;
    with_config(|c| c.lines = c.lines.saturating_add(1));
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn rotate(path: &std::path::Path, max_files: usize, date: &str) -> Result<(), String> {
    let max_files = max_files.max(1);
    let oldest = numbered(path, max_files, date);
    if oldest.exists() {
        std::fs::remove_file(&oldest)
            .map_err(|e| format!("cannot remove old log {}: {}", oldest.display(), e))?;
    }
    for index in (1..max_files).rev() {
        let from = numbered(path, index, date);
        if from.exists() {
            let to = numbered(path, index + 1, date);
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
    let first = numbered(path, 1, date);
    if path.exists() {
        std::fs::rename(path, &first).map_err(|e| {
            format!("cannot rotate log {}: {}", path.display(), e)
        })?;
    }
    with_config(|c| c.lines = 0);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn numbered(path: &std::path::Path, index: usize, date: &str) -> std::path::PathBuf {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("app");
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{}", e))
        .unwrap_or_default();
    let name = format!("{}-{}.{}{}", stem, date, index, ext);
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => std::path::PathBuf::from(name),
    }
}

#[cfg(target_arch = "wasm32")]
fn append_rolling(_path: &std::path::Path, _line: &str, _date: &str) -> Result<(), String> {
    Err("log file sink is not available in the WebAssembly runtime".to_string())
}

/// Civil date from days since 1970-01-01 (proleptic Gregorian, UTC).
fn civil_from_days(mut days: i64) -> (i64, u32, u32) {
    let mut year: i64 = 1970;
    loop {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let year_days: i64 = if leap { 366 } else { 365 };
        if days < year_days {
            break;
        }
        days -= year_days;
        year += 1;
    }
    let month_days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month: usize = 0;
    loop {
        let mut dim = month_days[month];
        if month == 1 && year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
            dim = 29;
        }
        if days < dim as i64 {
            break;
        }
        days -= dim as i64;
        month += 1;
    }
    (year, (month + 1) as u32, (days + 1) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_is_iso_utc() {
        let (full, date) = stamp_parts(1_765_372_800_000);
        assert_eq!(full.len(), 24);
        assert!(full.ends_with('Z'));
        assert_eq!(date.len(), 10);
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

    #[test]
    fn placeholder_substitution_fills_args() {
        let args = vec![Value::str("Neko"), Value::Int(427)];
        let out = format_message("player {} scored {}", &args).unwrap();
        assert_eq!(out, "player Neko scored 427");
    }

    #[test]
    fn placeholder_count_mismatch_errors() {
        let args = vec![Value::str("Neko")];
        let err = format_message("player {} scored {}", &args).unwrap_err();
        assert!(err.contains("2 placeholder") && err.contains("1 argument"));
    }

    #[test]
    fn fixed_clock_produces_stable_stamp() {
        let (a, _) = stamp_parts(1_765_372_800_000);
        let (b, _) = stamp_parts(1_765_372_800_000);
        assert_eq!(a, b);
    }
}
