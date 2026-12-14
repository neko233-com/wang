//! Source formatter for Wang.
//!
//! The formatter is deliberately conservative: it normalizes indentation,
//! trailing whitespace and blank-line runs without reflowing expressions. Lines
//! that begin inside a multiline string, raw string or block comment are copied
//! byte-for-byte, so formatting cannot change program behavior. Callers that
//! write files must validate the source with [`validate_syntax`] first and the
//! formatted text afterwards.

use std::path::Path;

use crate::parser::parse_file;
use crate::source::{Severity, SourceFile};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatResult {
    pub text: String,
    pub changed: bool,
}

/// Reject files that do not parse. Used before writing formatted output and by
/// `wang format --check`; a formatter must never rewrite invalid source.
pub fn validate_syntax(path: &Path, source: &str) -> Result<(), String> {
    let file = SourceFile::new(path.to_path_buf(), source.to_string());
    let diagnostics = if path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().ends_with(".script.wang"))
    {
        crate::parser::parse_script(file, crate::parser::ScriptInput::None).2
    } else {
        parse_file(file).1
    };
    if let Some(diagnostic) = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.severity == Severity::Error)
    {
        return Err(format!("{}: {}", path.display(), diagnostic.message));
    }
    Ok(())
}

pub fn format_source(source: &str) -> FormatResult {
    if let Some(rest) = source.strip_prefix('\u{feff}') {
        let formatted = format_body(rest);
        return FormatResult {
            text: format!("\u{feff}{}", formatted.text),
            changed: formatted.changed,
        };
    }
    format_body(source)
}

fn format_body(source: &str) -> FormatResult {
    let mut out = String::with_capacity(source.len());
    let mut indent: usize = 0;
    let mut state = ScanState::default();
    let mut previous_blank = false;

    for piece in source.split_inclusive('\n') {
        let (body, eol) = split_eol(piece);

        if out.is_empty() && body.starts_with("#!") {
            out.push_str(piece);
            continue;
        }

        if state.at_line_start() {
            // Inside a multiline literal or block comment: preserve exactly.
            out.push_str(body);
            out.push_str(eol);
            // A delimiter may close mid-line, followed by executable code.
            indent = indent.saturating_add_signed(scan_line(body, &mut state) as isize);
            previous_blank = false;
            continue;
        }

        let trimmed = body.trim_start_matches([' ', '\t']);
        if trimmed.is_empty() {
            if !previous_blank && !out.is_empty() && !eol.is_empty() {
                out.push_str(eol);
            }
            previous_blank = true;
            continue;
        }
        previous_blank = false;

        let (leading_closers, after_closers) = strip_leading_closers(trimmed);
        indent = indent.saturating_sub(leading_closers);

        // Editor callers may format an incomplete buffer without validation.
        // Do not amplify a run of unmatched open braces into quadratic output.
        if indent > crate::parser::MAX_SYNTAX_DEPTH + 2 {
            return FormatResult {
                text: source.to_owned(),
                changed: false,
            };
        }
        let delta = scan_line(after_closers, &mut state);
        out.push_str(&" ".repeat(indent * 4));
        // On the opening line trailing spaces may already be literal data.
        out.push_str(if state.at_line_start() {
            trimmed
        } else {
            trimmed.trim_end_matches([' ', '\t'])
        });
        out.push_str(eol);

        indent = indent.saturating_add_signed(delta as isize);
    }

    let mut text = out;
    // At most one blank line survived the main loop. Remove only its EOL.
    if previous_blank {
        if text.ends_with("\n\r\n") {
            text.truncate(text.len() - 2);
        } else if text.ends_with("\n\n") {
            text.pop();
        }
    }
    let changed = text != source;
    FormatResult { text, changed }
}

fn split_eol(piece: &str) -> (&str, &str) {
    if let Some(stripped) = piece.strip_suffix("\r\n") {
        (stripped, "\r\n")
    } else if let Some(stripped) = piece.strip_suffix('\n') {
        (stripped, "\n")
    } else {
        (piece, "")
    }
}

fn strip_leading_closers(line: &str) -> (usize, &str) {
    let mut count = 0;
    let mut rest = line;
    while let Some(after) = rest.strip_prefix('}') {
        // A line starting with `}` may continue with `else`, `)`, `,` or `;`.
        count += 1;
        rest = after.trim_start();
    }
    (count, rest)
}

#[derive(Debug, Clone, Copy, Default)]
struct ScanState {
    block_depth: usize,
    in_string: bool,
    escaped: bool,
    raw_hashes: Option<usize>,
}

impl ScanState {
    fn at_line_start(&self) -> bool {
        self.block_depth != 0 || self.in_string || self.raw_hashes.is_some()
    }
}

/// Count net braces outside strings and comments, updating the scanner state.
fn scan_line(line: &str, state: &mut ScanState) -> i32 {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut delta: i32 = 0;

    while i < bytes.len() {
        let c = bytes[i] as char;

        if state.block_depth > 0 {
            if c == '/' && bytes.get(i + 1) == Some(&b'*') {
                state.block_depth += 1;
                i += 2;
            } else if c == '*' && bytes.get(i + 1) == Some(&b'/') {
                state.block_depth -= 1;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }

        if let Some(hashes) = state.raw_hashes {
            if c == '"' {
                let mut j = i + 1;
                let mut matched = true;
                for _ in 0..hashes {
                    if bytes.get(j) != Some(&b'#') {
                        matched = false;
                        break;
                    }
                    j += 1;
                }
                if matched {
                    state.raw_hashes = None;
                    i = j;
                    continue;
                }
            }
            i += 1;
            continue;
        }

        if state.in_string {
            if state.escaped {
                state.escaped = false;
            } else if c == '\\' {
                state.escaped = true;
            } else if c == '"' {
                state.in_string = false;
            }
            i += 1;
            continue;
        }

        match c {
            '/' if bytes.get(i + 1) == Some(&b'/') => break,
            '/' if bytes.get(i + 1) == Some(&b'*') => {
                state.block_depth = 1;
                i += 2;
            }
            '"' => {
                state.in_string = true;
                i += 1;
            }
            'r' if is_raw_string_start(bytes, i) => {
                let mut j = i + 1;
                let mut hashes = 0;
                while bytes.get(j) == Some(&b'#') {
                    hashes += 1;
                    j += 1;
                }
                if bytes.get(j) == Some(&b'"') {
                    state.raw_hashes = Some(hashes);
                    i = j + 1;
                } else {
                    i += 1;
                }
            }
            '{' => {
                delta += 1;
                i += 1;
            }
            '}' => {
                delta -= 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    delta
}

fn is_raw_string_start(bytes: &[u8], i: usize) -> bool {
    // `r"..."` or `r#"..."#`; require a non-identifier byte before `r`.
    if i > 0 {
        let prev = bytes[i - 1] as char;
        if prev.is_alphanumeric() || prev == '_' {
            return false;
        }
    }
    let mut j = i + 1;
    while bytes.get(j) == Some(&b'#') {
        j += 1;
    }
    bytes.get(j) == Some(&b'"')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_indentation_and_preserves_strings() {
        let source = "fn main() {\nlet x = \"a{b}\";\nif x == \"}\" {\nio.println(x)\n}\n}\n";
        let result = format_source(source);
        assert!(result.changed);
        assert_eq!(
            result.text,
            "fn main() {\n    let x = \"a{b}\";\n    if x == \"}\" {\n        io.println(x)\n    }\n}\n"
        );
        assert_eq!(
            format_source(&result.text),
            FormatResult {
                text: result.text,
                changed: false
            }
        );
    }

    #[test]
    fn keeps_comments_and_block_comments() {
        let source = "// header\nfn main() { /* { not a brace */\n io.println(\"ok\");\n}\n";
        let result = format_source(source);
        assert_eq!(
            result.text,
            "// header\nfn main() { /* { not a brace */\n    io.println(\"ok\");\n}\n"
        );
    }

    #[test]
    fn collapses_blank_line_runs() {
        let result = format_source("fn a() {\n\n\n}\n\n\n");
        assert_eq!(result.text, "fn a() {\n\n}\n");
    }

    #[test]
    fn preserves_multiline_raw_string_contents() {
        let source = "fn main() {\nlet s = r#\"line1\n  line2\nline3\"#\nio.println(s)\n}\n";
        let result = format_source(source);
        assert_eq!(
            result.text,
            "fn main() {\n    let s = r#\"line1\n  line2\nline3\"#\n    io.println(s)\n}\n"
        );
        assert_eq!(
            format_source(&result.text),
            FormatResult {
                text: result.text,
                changed: false
            }
        );
    }

    #[test]
    fn preserves_multiline_string_and_crlf() {
        let source = "fn main() {\r\nlet s = \"a\r\n  b\"\r\n}\r\n";
        let result = format_source(source);
        assert_eq!(
            result.text,
            "fn main() {\r\n    let s = \"a\r\n  b\"\r\n}\r\n"
        );
    }

    #[test]
    fn rejects_invalid_source() {
        let path = Path::new("broken.wang");
        assert!(validate_syntax(path, "fn main() {\nlet a = ;\n}\n").is_err());
        assert!(validate_syntax(path, "fn main() {\nlet a = 1;\n}\n").is_ok());
    }
}
