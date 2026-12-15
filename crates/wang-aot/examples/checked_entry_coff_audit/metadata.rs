//! Small known-record privacy triage, not a sanitizer or clearance check.
use crate::{Audit, u32_at};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Serialize)]
pub(crate) struct Privacy {
    indicators: BTreeSet<&'static str>,
    indeterminate_records: BTreeSet<&'static str>,
    codeview_sections: u32,
    codeview_filename_references: u32,
}

impl Privacy {
    pub(crate) fn new() -> Self {
        Self { indicators: BTreeSet::new(), indeterminate_records: BTreeSet::new(),
            codeview_sections: 0, codeview_filename_references: 0 }
    }

    pub(crate) fn positive(&self) -> bool { !self.indicators.is_empty() }
    pub(crate) fn indeterminate(&self) -> bool { !self.indeterminate_records.is_empty() }
    pub(crate) fn unknown(&mut self, category: &'static str) {
        self.indeterminate_records.insert(category);
    }
    pub(crate) fn path_text(&mut self, category: &'static str, text: &[u8]) {
        if text.len() > 65_536 {
            self.unknown("oversize_text_record");
            return;
        }
        if std::str::from_utf8(text).is_err() {
            self.unknown("undecoded_text_encoding");
        }
        if possible_ascii_path(text) {
            self.indicators.insert(category);
        }
    }

    pub(crate) fn supplementary(&mut self, raw: &[u8]) {
        if possible_ascii_path(raw) { self.indicators.insert("supplementary_ascii"); }
        if raw.windows(6).any(|s| s[1] == 0 && s[3] == 0 && s[5] == 0 &&
            (drive(s[0], s[2], s[4]) || (s[0] == b'\\' && s[2] == b'\\' && s[4].is_ascii_alphanumeric())))
        {
            self.indicators.insert("supplementary_utf16le");
        }
    }

    pub(crate) fn coff_strings(&mut self, b: &[u8]) -> Audit<()> {
        if !b.is_empty() && b.last() != Some(&0) { return Err("unterminated_coff_strings"); }
        for name in b.split(|&c| c == 0) { self.path_text("coff_string_table", name); }
        Ok(())
    }

    pub(crate) fn codeview(&mut self, b: &[u8]) -> Audit<()> {
        self.codeview_sections += 1;
        if b.len() > 8 * 1024 * 1024 {
            return Err("codeview_size_limit");
        }
        if b.len() < 4 { return Err("truncated_codeview_signature"); }
        if u32_at(b, 0)? != 4 {
            self.unknown("non_c13_codeview");
            return Ok(());
        }
        let mut at = 4usize;
        let mut names = None;
        let mut checksums = None;
        let mut seen = 0;
        while at < b.len() {
            seen += 1;
            if seen > 16_384 { return Err("codeview_subsection_limit"); }
            let header = b.get(at..at + 8).ok_or("truncated_codeview_subsection")?;
            let tag = u32_at(header, 0)?;
            let len = u32_at(header, 4)? as usize;
            at += 8;
            let end = at.checked_add(len).filter(|&end| end <= b.len()).ok_or("invalid_codeview_subsection")?;
            let payload = &b[at..end];
            let aligned = align4(end)?;
            let padding = b.get(end..aligned).ok_or("invalid_codeview_padding")?;
            if padding.iter().any(|&x| x != 0) { self.unknown("nonzero_codeview_padding"); }
            at = aligned;
            match tag {
                0xf1 => self.symbol_records(payload)?,
                0xf3 => {
                    if names.replace(payload).is_some() { return Err("duplicate_codeview_string_table"); }
                    if payload.first() != Some(&0) || payload.last() != Some(&0) {
                        return Err("invalid_codeview_string_table");
                    }
                    for name in payload.split(|&c| c == 0) { self.path_text("codeview_string_table", name); }
                }
                0xf4 => {
                    if checksums.replace(payload).is_some() { return Err("duplicate_codeview_checksums"); }
                }
                _ => self.unknown("unsupported_codeview_subsection"),
            }
        }
        if let Some(checksums) = checksums {
            // A contribution may defer this reference to another contribution.
            // Without a local table, no guess or COFF-global lookup is allowed.
            if let Some(names) = names { self.filename_refs(checksums, names)?; }
            else { self.unknown("cross_contribution_codeview_filename_refs"); }
        }
        Ok(())
    }

    fn filename_refs(&mut self, records: &[u8], names: &[u8]) -> Audit<()> {
        let mut at = 0usize;
        while at < records.len() {
            if self.codeview_filename_references >= 65_536 { return Err("codeview_filename_limit"); }
            let header = records.get(at..at + 6).ok_or("truncated_codeview_filename")?;
            let idx = u32_at(header, 0)? as usize;
            let size = usize::from(header[4]);
            let kind = header[5];
            if idx >= names.len() || (idx != 0 && names[idx - 1] != 0) {
                return Err("bad_codeview_filename_reference");
            }
            let end = align4(at + 6 + size)?;
            let padding = records.get(at + 6 + size..end).ok_or("truncated_codeview_checksum")?;
            if padding.iter().any(|&x| x != 0) { self.unknown("nonzero_checksum_padding"); }
            if ![(0, 0), (1, 16), (2, 20), (3, 32)].contains(&(kind, size)) {
                self.unknown("unsupported_codeview_checksum");
            }
            let text = zero_string(&names[idx..])?.0;
            self.path_text("codeview_referenced_filename", text);
            self.codeview_filename_references += 1;
            at = end;
        }
        Ok(())
    }

    fn symbol_records(&mut self, mut b: &[u8]) -> Audit<()> {
        let mut count = 0;
        while !b.is_empty() {
            count += 1;
            if count > 65_536 { return Err("codeview_symbol_limit"); }
            let [lo, hi, t0, t1, ..] = b else { return Err("truncated_codeview_symbol"); };
            let len = usize::from(u16::from_le_bytes([*lo, *hi]));
            if len < 2 || len + 2 > b.len() { return Err("invalid_codeview_symbol_length"); }
            let record = &b[4..len + 2];
            b = &b[len + 2..];
            match u16::from_le_bytes([*t0, *t1]) {
                0x1101 => self.one_cv_string(record, 4, "codeview_object_name")?,
                0x113c => self.one_cv_string(record, 22, "codeview_compiler_label")?,
                0x113d => {
                    let (&reserved, mut items) = record.split_first().ok_or("truncated_codeview_environment")?;
                    if reserved != 0 { self.unknown("codeview_environment_flags"); }
                    let mut count = 0;
                    loop {
                        let (text, remaining) = zero_string(items)?;
                        if text.is_empty() {
                            if count % 2 != 0 { return Err("unpaired_codeview_environment"); }
                            if remaining.iter().any(|&x| x != 0) { self.unknown("codeview_symbol_padding"); }
                            break;
                        }
                        count += 1;
                        if count > 4096 { return Err("codeview_environment_limit"); }
                        self.path_text("codeview_environment", text);
                        items = remaining;
                    }
                }
                _ => self.unknown("unsupported_codeview_symbol"),
            }
        }
        Ok(())
    }

    fn one_cv_string(&mut self, record: &[u8], after: usize, kind: &'static str) -> Audit<()> {
        let (text, padding) = zero_string(record.get(after..).ok_or("truncated_codeview_text")?)?;
        self.path_text(kind, text);
        if padding.iter().any(|&x| x != 0) { self.unknown("codeview_symbol_padding"); }
        Ok(())
    }
}

fn align4(n: usize) -> Audit<usize> { n.checked_add(3).map(|x| x & !3).ok_or("alignment_overflow") }
fn zero_string(b: &[u8]) -> Audit<(&[u8], &[u8])> {
    let at = b.iter().position(|&c| c == 0).ok_or("unterminated_metadata_text")?;
    Ok((&b[..at], &b[at + 1..]))
}
fn drive(letter: u8, sep: u8, slash: u8) -> bool {
    letter.is_ascii_alphabetic() && sep == b':' && matches!(slash, b'\\' | b'/')
}
fn possible_ascii_path(text: &[u8]) -> bool {
    text.windows(3).any(|w| drive(w[0], w[1], w[2]) ||
        (w[0] == b'\\' && w[1] == b'\\' && (w[2].is_ascii_alphanumeric() || matches!(w[2], b'?' | b'.'))))
        || [b"/home/".as_slice(), b"/Users/".as_slice(), b"file:/".as_slice(),
            b"/tmp/".as_slice(), b"/private/".as_slice()].iter().any(|needle|
                text.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subsection(b: &mut Vec<u8>, tag: u32, data: &[u8]) {
        b.extend(tag.to_le_bytes());
        b.extend((data.len() as u32).to_le_bytes());
        b.extend(data);
        while b.len() % 4 != 0 { b.push(0); }
    }

    #[test]
    fn audited_reference_finds_but_never_serializes_path_text() {
        let mut b = 4u32.to_le_bytes().to_vec();
        subsection(&mut b, 0xf3, b"\0Q:\\synthetic\\unit.asm\0");
        subsection(&mut b, 0xf4, &[1, 0, 0, 0, 0, 0, 0, 0]);
        let mut result = Privacy::new();
        result.codeview(&b).expect("bounded benign fixture");
        assert_eq!(result.codeview_filename_references, 1);
        let encoded = serde_json::to_string(&result).unwrap();
        assert!(encoded.contains("codeview_referenced_filename"));
        assert!(!encoded.contains("synthetic"));
        assert!(!encoded.contains("unit.asm"));
    }

    #[test]
    fn unknown_c13_category_is_not_negatively_certified() {
        let mut b = 4u32.to_le_bytes().to_vec();
        subsection(&mut b, 0xf5, &[1, 2]);
        let mut result = Privacy::new();
        result.codeview(&b).unwrap();
        assert!(!result.positive());
        assert!(result.indeterminate());
    }

    #[test]
    fn bad_filename_offset_refuses_structural_claim() {
        let mut b = 4u32.to_le_bytes().to_vec();
        subsection(&mut b, 0xf3, b"\0unit.asm\0");
        subsection(&mut b, 0xf4, &[2, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(Privacy::new().codeview(&b), Err("bad_codeview_filename_reference"));
    }
}
