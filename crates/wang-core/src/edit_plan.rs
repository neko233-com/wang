//! A deterministic read-only edit plan over exact UTF-8 source bytes.
//! This module never reads or writes a workspace. The caller supplies
//! workspace admission, symbol binding, and aggregate source-set limits.

use serde::Serialize;
use sha2::{Digest, Sha256};

pub const MAX_FILE_BYTES: usize = 1024 * 1024;
pub const MAX_FILE_EDITS: usize = 2048;
const MAX_RELATIVE_PATH_BYTES: usize = 240;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RawEdit {
    /// Inclusive UTF-8 byte offset into the original file.
    pub start: usize,
    /// Exclusive UTF-8 byte offset into the original file.
    pub end: usize,
    pub old: String,
    pub replacement: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlannedFile {
    pub path: String,
    pub base_sha256: String,
    pub result_sha256: String,
    /// Ascending and nonoverlapping, all relative to the original bytes.
    pub edits: Vec<RawEdit>,
}

fn portable_component(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".."
        || name.starts_with(' ') || name.ends_with(['.', ' '])
        || name.chars().any(|ch| ch.is_control() || matches!(ch, '\\' | ':' | '"' | '<' | '>' | '|' | '?' | '*'))
    { return false; }
    let stem = name.split('.').next().unwrap_or_default().trim_end_matches(' ').to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") { return false; }
    !stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT")).is_some_and(|suffix| {
        matches!(suffix, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "\u{b9}" | "\u{b2}" | "\u{b3}")
    })
}

/// Validate and normalize order without changing coordinates or file bytes.
/// Both input and output are capped; any refusal returns no plan or overlay.
/// This is replacement-only: empty spans, empty replacements, and identity
/// replacements are outside the rename plan lane. The path is a syntactic,
/// portable exact label; the caller must exclude physical aliases/redirection.
pub fn plan_file(path: &str, original: &str, mut edits: Vec<RawEdit>) -> Result<(PlannedFile, String), String> {
    if path.len() > MAX_RELATIVE_PATH_BYTES || !path.split('/').all(portable_component) {
        return Err("rename plan requires an exact portable workspace-relative file path".into());
    }
    if original.len() > MAX_FILE_BYTES {
        return Err("rename plan source exceeds its byte budget".into());
    }
    if edits.is_empty() || edits.len() > MAX_FILE_EDITS {
        return Err("rename plan requires a nonempty bounded edit list".into());
    }
    edits.sort_unstable_by_key(|edit| (edit.start, edit.end));
    let (mut previous_end, mut removed, mut replaced) = (0usize, 0usize, 0usize);
    for edit in &edits {
        if edit.start < previous_end || edit.start >= edit.end {
            return Err("rename plan has overlapping or empty source ranges".into());
        }
        if original.get(edit.start..edit.end) != Some(edit.old.as_str()) {
            return Err("rename plan range is not an exact UTF-8 match for its expected old text".into());
        }
        if edit.replacement.is_empty() || edit.old == edit.replacement {
            return Err("rename plan replacement must be nonempty and changed".into());
        }
        removed = removed.checked_add(edit.old.len()).ok_or("rename plan removed-byte count overflow")?;
        replaced = replaced.checked_add(edit.replacement.len()).filter(|&n| n <= MAX_FILE_BYTES)
            .ok_or("rename plan replacement bytes exceed budget")?;
        previous_end = edit.end;
    }
    let output_len = original.len().checked_sub(removed).and_then(|n| n.checked_add(replaced))
        .filter(|&n| n <= MAX_FILE_BYTES).ok_or("rename plan output exceeds its byte budget")?;
    let mut overlay = String::new();
    overlay.try_reserve_exact(output_len).map_err(|_| "rename plan output allocation refused")?;
    previous_end = 0;
    for edit in &edits {
        overlay.push_str(&original[previous_end..edit.start]);
        overlay.push_str(&edit.replacement);
        previous_end = edit.end;
    }
    overlay.push_str(&original[previous_end..]);
    let plan = PlannedFile {
        path: path.to_owned(),
        base_sha256: hex::encode(Sha256::digest(original.as_bytes())),
        result_sha256: hex::encode(Sha256::digest(overlay.as_bytes())),
        edits,
    };
    Ok((plan, overlay))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(start: usize, end: usize, old: &str, replacement: &str) -> RawEdit {
        RawEdit { start, end, old: old.into(), replacement: replacement.into() }
    }

    #[test]
    fn ordered_original_byte_edits_preserve_bom_crlf_and_other_unicode() {
        let source = "\u{feff}// \u{1f3ae}\r\nfn render() { render(); }\r\n";
        let declaration = source.find("render").unwrap();
        let reference = source.rfind("render").unwrap();
        let (file, overlay) = plan_file("src/game.wang", source,
            vec![edit(reference, reference + 6, "render", "draw_frame"), edit(declaration, declaration + 6, "render", "draw_frame")]).unwrap();
        assert_eq!(file.path, "src/game.wang");
        assert_eq!((file.edits[0].start, file.edits[1].start), (declaration, reference));
        assert_eq!(overlay, "\u{feff}// \u{1f3ae}\r\nfn draw_frame() { draw_frame(); }\r\n");
        assert_eq!(file.base_sha256, hex::encode(Sha256::digest(source.as_bytes())));
        assert_eq!(file.result_sha256, hex::encode(Sha256::digest(overlay.as_bytes())));
        let json = serde_json::to_value(file).unwrap();
        assert_eq!(json["edits"][0]["old"], "render");
    }

    #[test]
    fn malformed_scope_ranges_and_expected_bytes_refuse_whole_file() {
        for path in ["", "../main.wang", "/main.wang", "src/../main.wang", "src//main.wang",
            "C:/main.wang", "src\\main.wang", "src/NUL.txt", "src/LPT\u{b9}.wang", "src/dir. /main.wang"] {
            assert!(plan_file(path, "foo", vec![edit(0, 3, "foo", "bar")]).is_err(), "{path}");
        }
        for bad in [
            vec![edit(0, 1, "x", "c"), edit(0, 1, "x", "d")],
            vec![edit(2, 5, "bad", "bar")],
            vec![edit(1, 2, "e", "bar")],
            vec![edit(2, 2, "", "bar")],
            vec![edit(0, 1, "x", "")],
            vec![edit(0, 1, "x", "x")],
        ] {
            assert!(plan_file("src/game.wang", "x\u{e9}end", bad).is_err());
        }
        assert!(plan_file("main.wang", "a", vec![edit(0, usize::MAX, "a", "b")]).is_err());
    }

    #[test]
    fn source_result_and_edit_counts_have_independent_caps() {
        let source = "a".repeat(MAX_FILE_BYTES);
        assert!(plan_file("main.wang", &source, vec![edit(0, 1, "a", "b")]).is_ok());
        assert!(plan_file("main.wang", &source, vec![edit(0, 1, "a", "bb")]).is_err());
        assert!(plan_file("main.wang", &(source + "a"), vec![edit(0, 1, "a", "b")]).is_err());
        let edits = (0..=MAX_FILE_EDITS).map(|i| edit(i, i + 1, "a", "b")).collect();
        assert!(plan_file("main.wang", &"a".repeat(MAX_FILE_EDITS + 1), edits).is_err());
    }
}
