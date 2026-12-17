//! Deterministic, read-only unified diff from semantically checked files.
//! Only exact unquoted Git-compatible path labels and complete text lines
//! are admitted; no patch consumer or workspace writer lives here.

use super::{PlannedFile, Refusal};

const MAX_LINES: usize = 4096;
const MAX_PATCH_BYTES: usize = 256 * 1024;
const CONTEXT: usize = 3;

pub(super) const HANDOFF: Refusal = Refusal {
    code: "E_REFACTOR_PATCH_HANDOFF",
    message: "patch handoff requires one bounded text file with an unquoted portable path and complete LF or CRLF lines",
};

pub(super) const MULTI_HANDOFF: Refusal = Refusal {
    code: HANDOFF.code,
    message: "multi-file patch handoff requires unquoted portable paths, complete LF or CRLF lines, and one shared patch budget",
};

struct Line<'a> {
    start: usize,
    body: &'a str,
    ending: &'a str,
}

fn lines(text: &str) -> Result<Vec<Line<'_>>, Refusal> {
    let mut lines = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        if lines.len() == MAX_LINES { return Err(HANDOFF); }
        let without_lf = line.strip_suffix('\n').ok_or(HANDOFF)?;
        let (body, ending) = without_lf.strip_suffix('\r')
            .map_or((without_lf, "\n"), |body| (body, "\r\n"));
        if body.chars().any(|ch| ch.is_control() && ch != '\t') { return Err(HANDOFF); }
        lines.push(Line { start, body, ending });
        start += line.len();
    }
    Ok(lines)
}

fn push(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), Refusal> {
    if out.len().checked_add(bytes.len()).is_none_or(|total| total > MAX_PATCH_BYTES) { return Err(HANDOFF); }
    out.extend_from_slice(bytes);
    Ok(())
}

fn emit_line(out: &mut Vec<u8>, prefix: u8, line: &Line<'_>) -> Result<(), Refusal> {
    push(out, &[prefix])?;
    push(out, line.body.as_bytes())?;
    push(out, line.ending.as_bytes())
}

// The caller does not publish this buffer until every file, the overlay,
// and the original snapshot pass. The byte ceiling is shared across files.
pub(super) fn render_into(out: &mut Vec<u8>, file: &PlannedFile, before: &str, after: &str) -> Result<(), Refusal> {
    // This is narrower than the JSON preview and does not infer quoting or
    // rewrite separators. Existing edit_plan/source admission owned file
    // identity before these bytes reach the renderer.
    let path = file.path.as_str();
    if !path.ends_with(".wang")
        || !path.split('/').all(|part| !part.is_empty() && !part.starts_with('.') &&
            part.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)))
    {
        return Err(HANDOFF);
    }
    let old = lines(before)?;
    let new = lines(after)?;
    if old.len() != new.len() || old.is_empty() || file.edits.is_empty() { return Err(HANDOFF); }
    let mut changed = vec![false; old.len()];
    for edit in &file.edits {
        let line = old.partition_point(|line| line.start <= edit.start).checked_sub(1).ok_or(HANDOFF)?;
        if edit.start >= edit.end || edit.end > old[line].start + old[line].body.len()
            || before.get(edit.start..edit.end) != Some(edit.old.as_str())
            || edit.replacement.contains(['\r', '\n'])
        {
            return Err(HANDOFF);
        }
        changed[line] = true;
    }
    let mut hunks: Vec<(usize, usize)> = Vec::new();
    for (index, ((before, after), changed)) in old.iter().zip(&new).zip(&changed).enumerate() {
        if before.ending != after.ending || *changed != (before.body != after.body) {
            return Err(HANDOFF);
        }
        if !*changed { continue; }
        let (first, last) = (index.saturating_sub(CONTEXT), (index + CONTEXT + 1).min(old.len()));
        if let Some(hunk) = hunks.last_mut().filter(|hunk| first <= hunk.1) {
            hunk.1 = hunk.1.max(last);
        } else {
            hunks.push((first, last));
        }
    }
    if hunks.is_empty() { return Err(HANDOFF); }
    push(out, format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n").as_bytes())?;
    for (first, last) in hunks {
        let one_based = first + 1;
        let length = last - first;
        push(out, format!("@@ -{one_based},{length} +{one_based},{length} @@\n").as_bytes())?;
        let mut index = first;
        while index < last {
            if !changed[index] {
                emit_line(out, b' ', &old[index])?;
                index += 1;
                continue;
            }
            let begin = index;
            while index < last && changed[index] { index += 1; }
            for line in &old[begin..index] { emit_line(out, b'-', line)?; }
            for line in &new[begin..index] { emit_line(out, b'+', line)?; }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit_plan::{plan_file, RawEdit};

    fn render(file: &PlannedFile, before: &str, after: &str) -> Result<Vec<u8>, Refusal> {
        let mut out = Vec::new();
        render_into(&mut out, file, before, after)?;
        Ok(out)
    }

    #[test]
    fn localized_hunks_preserve_crlf_and_raw_utf8_context() {
        let source = concat!("let Paint;\r\n", "// é🌱\r\n", "a\r\n", "b\r\n", "c\r\n",
            "d\r\n", "e\r\n", "f\r\n", "g\r\n", "h\r\n", "let Paint;\r\n");
        let edits = [source.find("Paint").unwrap(), source.rfind("Paint").unwrap()]
            .into_iter().map(|start| RawEdit { start, end: start + 5, old: "Paint".into(),
                replacement: "Draw".into() }).collect();
        let (plan, overlay) = plan_file("src/main.wang", source, edits).unwrap();
        let output = render(&plan, source, &overlay).unwrap();
        assert_eq!(output, concat!(
            "diff --git a/src/main.wang b/src/main.wang\n--- a/src/main.wang\n+++ b/src/main.wang\n",
            "@@ -1,4 +1,4 @@\n-let Paint;\r\n+let Draw;\r\n // é🌱\r\n a\r\n b\r\n",
            "@@ -8,4 +8,4 @@\n f\r\n g\r\n h\r\n-let Paint;\r\n+let Draw;\r\n",
        ).as_bytes());
        assert!(render(&plan, source, &overlay.replace("\r\n", "\n")).is_err());
    }

    #[test]
    fn files_share_one_patch_byte_budget() {
        let edit = || RawEdit { start: 0, end: 5, old: "Paint".into(), replacement: "Draw".into() };
        let before = "Paint\n";
        let (a, after_a) = plan_file("a.wang", before, vec![edit()]).unwrap();
        let (b, after_b) = plan_file("b.wang", before, vec![edit()]).unwrap();
        let a_len = render(&a, before, &after_a).unwrap().len();
        let b_len = render(&b, before, &after_b).unwrap().len();
        let mut out = vec![b'x'; MAX_PATCH_BYTES - a_len - b_len + 1];
        render_into(&mut out, &a, before, &after_a).unwrap();
        assert!(render_into(&mut out, &b, before, &after_b).is_err());
        assert!(out.len() <= MAX_PATCH_BYTES);
    }

    #[test]
    fn unsupported_handoff_returns_no_patch() {
        let edit = || RawEdit { start: 0, end: 5, old: "Paint".into(), replacement: "Draw".into() };
        for (path, before) in [
            ("src/with space.wang", "Paint\n"), ("src/.hidden/main.wang", "Paint\n"),
            ("main.wang", "Paint"), ("main.wang", "Paint\ra\n"),
            ("main.wang", "Paint\x1b\n"),
        ] {
            let (file, after) = plan_file(path, before, vec![edit()]).unwrap();
            assert!(render(&file, before, &after).is_err());
        }
        let oversized = format!("Paint{}\n", " ".repeat(MAX_PATCH_BYTES));
        let (file, after) = plan_file("main.wang", &oversized, vec![edit()]).unwrap();
        assert!(render(&file, &oversized, &after).is_err());
    }
}
