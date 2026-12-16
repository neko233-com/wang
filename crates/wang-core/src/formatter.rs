//! Source formatter for Wang.
//!
//! The formatter is deliberately conservative: it normalizes indentation,
//! trailing whitespace and blank-line runs without reflowing expressions. Lines
//! that begin inside a multiline string, raw string or block comment are copied
//! byte-for-byte, so formatting cannot change program behavior. Callers that
//! write files must validate the source with [`validate_syntax`] first and the
//! formatted text afterwards.

use std::path::Path;

use crate::lexer::{lex_range, TokenKind};
use crate::parser::parse_file;
use crate::source::{Severity, SourceFile, Span};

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
    // Editor buffers can be incomplete. Never trust recovered quote
    // boundaries; the CLI reports syntax errors before reaching this point.
    let Some(literals) = literal_spans(source) else {
        return FormatResult {
            text: source.to_owned(),
            changed: false,
        };
    };
    let mut out = String::with_capacity(source.len());
    let mut indent: usize = 0;
    let mut state = ScanState {
        literals: &literals,
        ..Default::default()
    };
    let mut offset = 0;
    let mut previous_blank = false;

    for piece in source.split_inclusive('\n') {
        let start = offset;
        offset += piece.len();
        let (body, eol) = split_eol(piece);

        if out.is_empty() && body.starts_with("#!") {
            out.push_str(piece);
            continue;
        }

        if state.protected(start) {
            // Inside a multiline literal or block comment: preserve exactly.
            out.push_str(body);
            out.push_str(eol);
            // A delimiter may close mid-line, followed by executable code.
            indent = indent.saturating_add_signed(scan_line(body, start, &mut state).delta as isize);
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
        let code_start = start + body.len() - after_closers.len();
        let scanned = scan_line(after_closers, code_start, &mut state);
        out.push_str(&" ".repeat(indent * 4));
        // Trailing spaces may be part of a literal or comment, not code.
        out.push_str(if scanned.line_comment || state.protected(offset) {
            trimmed
        } else {
            trimmed.trim_end_matches([' ', '\t'])
        });
        out.push_str(eol);

        indent = indent.saturating_add_signed(scanned.delta as isize);
    }

    // Literal spans fall back on lexer diagnostics when a quote is present.
    // A quote-free unfinished nested comment has no lexer pass; preserve that
    // partial editor buffer too, rather than writing a prefix of a format.
    if state.block_depth != 0 {
        return FormatResult {
            text: source.to_owned(),
            changed: false,
        };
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

/// Ordinary (including interpolated), raw and byte literals each occupy
/// one lexer token. Keep the original byte range, not its decoded value.
/// A script's shebang is not code and may itself contain unmatched quotes.
fn literal_spans(source: &str) -> Option<Vec<Span>> {
    if !source.contains('"') {
        return Some(Vec::new());
    }
    u32::try_from(source.len()).ok()?;
    let start = if source.starts_with("#!") {
        source.find('\n').map_or(source.len(), |i| i + 1)
    } else {
        0
    };
    let (tokens, diagnostics) =
        lex_range(SourceFile::new("format.wang", source), start, source.len());
    if !diagnostics.is_empty() {
        return None;
    }
    Some(
        tokens
            .into_iter()
            .filter_map(|token| {
                matches!(token.kind, TokenKind::Str(_) | TokenKind::BytesLit(_))
                    .then_some(token.span)
            })
            .collect(),
    )
}

#[derive(Default)]
struct ScanState<'a> {
    block_depth: usize,
    literal_end: usize,
    literals: &'a [Span],
}

impl ScanState<'_> {
    fn protected(&self, offset: usize) -> bool {
        self.block_depth != 0 || self.literal_end > offset
    }
}

#[derive(Default)]
struct LineScan {
    delta: i32,
    line_comment: bool,
}

/// Count braces only in code. Once a literal opens, skip to its absolute
/// end and resume scanning immediately, even partway through a later line.
fn scan_line(line: &str, start: usize, state: &mut ScanState<'_>) -> LineScan {
    let bytes = line.as_bytes();
    let mut i = state.literal_end.saturating_sub(start);
    let mut scanned = LineScan::default();
    while i < bytes.len() {
        if let Some((span, rest)) = state.literals.split_first() {
            if span.start as usize == start + i {
                state.literals = rest;
                state.literal_end = span.end as usize;
                i = state.literal_end - start;
                continue;
            }
        }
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

        match c {
            '/' if bytes.get(i + 1) == Some(&b'/') => {
                scanned.line_comment = true;
                break;
            }
            '/' if bytes.get(i + 1) == Some(&b'*') => {
                state.block_depth = 1;
                i += 2;
            }
            '{' => {
                scanned.delta += 1;
                i += 1;
            }
            '}' => {
                scanned.delta -= 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    scanned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_indentation_and_preserves_strings() {
        let source = "fn main() {\nlet x = \"a{b}\";\nif (x == \"}\") {\nio.println(x)\n}\n}\n";
        let result = format_source(source);
        assert!(result.changed);
        assert_eq!(
            result.text,
            "fn main() {\n    let x = \"a{b}\";\n    if (x == \"}\") {\n        io.println(x)\n    }\n}\n"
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
