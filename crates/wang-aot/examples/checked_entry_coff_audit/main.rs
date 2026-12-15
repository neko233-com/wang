//! Explicit local tool. It is not part of wang, its runtime, or provisioning.
mod input;
mod metadata;

use object::endian::LittleEndian as LE;
use object::pe;
use object::read::coff::{CoffFile, Symbol};
use object::{FileKind, Object, ObjectSection, SectionIndex, SymbolIndex};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{self, Write};
use std::ops::Range;
use std::process::ExitCode;

type Audit<T> = Result<T, &'static str>;
const MAX_OBJECT: usize = 32 * 1024 * 1024;
const SCHEMA: &str = "wang-unapproved-coff-audit/1";
const ENTRY: &[&[u8]] = &[
    b"mainCRTStartup", b"wang_hex_encode", b"wang_fs_root_run_v1",
    b"wang_fs_root_after_v1", b"wang_fs_root_observe_v1", b"wang_fs_root_body_fault_v1",
    b"wang_fs_root_cancel_v1", b"wang_fs_root_worker_fault_v1", b"wang_fs_root_worker_stop_v1",
];
const STACK: &[&[u8]] = &[b"__chkstk", b"_chkstk"];
const MARKER_PREFIX: &str = "wang_fs_root_input_v1_";

#[derive(Clone, Copy)]
enum Role { Entry, Stack }
impl Role {
    fn name(self) -> &'static str {
        match self { Self::Entry => "entry-fs", Self::Stack => "chkstk" }
    }
}

#[derive(Serialize)]
struct SectionReport {
    index: usize,
    family: &'static str,
    declared_bytes: u32,
    size: usize,
    flags: u32,
    raw_sha256: String,
    relocation_count: usize,
    relocation_sha256: String,
}

#[derive(Serialize)]
struct Report {
    role: &'static str,
    machine: &'static str,
    object_bytes: usize,
    object_sha256: String,
    coff_timestamp: u32,
    sections: Vec<SectionReport>,
    primary_symbols: usize,
    auxiliary_records: usize,
    symbol_identities_sha256: String,
    external_undefined: usize,
    expected_public_roles: Vec<&'static str>,
    functional_projection_sha256: String,
    privacy: metadata::Privacy,
    privacy_cleared: bool,
    full_link_closure_verified: bool,
}

fn sha(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn field(h: &mut Sha256, bytes: &[u8]) {
    h.update((bytes.len() as u64).to_le_bytes());
    h.update(bytes);
}
fn checked_range(start: usize, len: usize, ceiling: usize) -> Audit<Range<usize>> {
    if len == 0 { return Err("empty_range"); }
    let end = start.checked_add(len).filter(|&x| x <= ceiling).ok_or("outside_object")?;
    Ok(start..end)
}
fn u32_at(b: &[u8], at: usize) -> Audit<u32> {
    let s = checked_range(at, 4, b.len())?;
    Ok(u32::from_le_bytes(b[s].try_into().map_err(|_| "invalid_u32")?))
}
fn lower_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn marker_ok(s: &str) -> bool { s.strip_prefix(MARKER_PREFIX).is_some_and(lower_hex) }

fn family(n: &[u8]) -> (&'static str, bool) {
    let rooted = |group: &[u8]| n == group || n.strip_prefix(group).is_some_and(|s| s.starts_with(b"$"));
    match n {
        b".debug$S" => ("codeview_symbols", false),
        b".debug$T" => ("codeview_types", false),
        b".chks64" => ("compiler_metadata", false),
        b".drectve" => ("link_directives", true),
        _ if rooted(b".text") => ("code", true),
        _ if rooted(b".rdata") => ("readonly_data", true),
        _ if rooted(b".data") => ("data", true),
        _ if rooted(b".bss") => ("uninitialized_data", true),
        _ if rooted(b".pdata") => ("unwind_table", true),
        _ if rooted(b".xdata") => ("unwind_data", true),
        _ => ("unclassified", true),
    }
}

fn inspect(b: &[u8], role: Role, marker: &str) -> Audit<Report> {
    if b.len() > MAX_OBJECT || !marker_ok(marker) || !matches!(FileKind::parse(b), Ok(FileKind::Coff)) {
        return Err("unsupported_object");
    }
    let file = CoffFile::<&[u8], pe::ImageFileHeader>::parse(b).map_err(|_| "invalid_coff")?;
    let hdr = file.coff_header();
    if hdr.machine.get(LE) != pe::IMAGE_FILE_MACHINE_AMD64 || hdr.size_of_optional_header.get(LE) != 0 {
        return Err("not_standard_amd64");
    }
    let section_count = usize::from(hdr.number_of_sections.get(LE));
    let raw_count = hdr.number_of_symbols.get(LE) as usize;
    if !(1..=4096).contains(&section_count) || !(1..=100_000).contains(&raw_count) {
        return Err("coff_table_limit");
    }
    let table_start = hdr.pointer_to_symbol_table.get(LE) as usize;
    let table_len = raw_count.checked_mul(18).ok_or("invalid_symbol_table")?;
    let header_len = section_count.checked_mul(40).and_then(|n| n.checked_add(20)).ok_or("invalid_section_table")?;
    let sym_range = checked_range(table_start, table_len, b.len())?;
    let strings_at = sym_range.end;
    let str_len = u32_at(b, strings_at)? as usize;
    if str_len < 4 { return Err("invalid_string_table"); }
    let str_range = checked_range(strings_at, str_len, b.len())?;
    if str_range.end != b.len() { return Err("unclassified_trailing_data"); }
    let strings = &b[str_range.start + 4..str_range.end];
    let mut occupied = vec![checked_range(0, header_len, b.len())?, sym_range, str_range.clone()];
    let mut privacy = metadata::Privacy::new();
    privacy.coff_strings(strings)?;
    let mut table = vec![None; raw_count];
    let syms = file.coff_symbol_table();
    if syms.len() != raw_count { return Err("invalid_symbol_table"); }
    let mut all_symbols = Sha256::new();
    let mut role_defs = vec![0u8; match role { Role::Entry => ENTRY.len(), Role::Stack => STACK.len() }];
    let expected = match role { Role::Entry => ENTRY, Role::Stack => STACK };
    let mut marker_defs = 0;
    let mut generated_anchors = [0u8; 2];
    let mut primary_count = 0;
    let mut external_undefined = 0;
    let expected_anchors = [b"main".as_slice(), b"wang_fs_root_image_v1".as_slice()];

    for (index, sym) in syms.iter() {
        primary_count += 1;
        let aux = sym.number_of_aux_symbols();
        let next = index.0.checked_add(1 + usize::from(aux)).filter(|&n| n <= raw_count).ok_or("invalid_auxiliary_span")?;
        let name = sym.name(syms.strings()).map_err(|_| "invalid_symbol_name")?;
        if sym.raw_name()[0] == 0 {
            if sym.raw_name()[..4] != [0; 4] { return Err("invalid_long_symbol_name"); }
            let off = u32::from_le_bytes(sym.raw_name()[4..8].try_into().map_err(|_| "invalid_long_symbol_name")?);
            if off < 4 || off as usize >= str_len { return Err("invalid_symbol_name_reference"); }
        }
        privacy.path_text("coff_symbol", name);
        let owner = sym.section_number().index().map(|x| x as usize);
        if owner.is_some_and(|x| !(1..=section_count).contains(&x)) { return Err("invalid_symbol_owner"); }
        let class = sym.storage_class();
        let mut id = Sha256::new();
        field(&mut id, name);
        field(&mut id, &sym.section_number().0.to_le_bytes());
        field(&mut id, &sym.value().to_le_bytes());
        field(&mut id, &sym.typ().0.to_le_bytes());
        field(&mut id, &[class.0, aux]);

        if class == pe::IMAGE_SYM_CLASS_FILE {
            if aux == 0 { return Err("missing_auxiliary_file_name"); }
            let file = syms.aux_file_name(index, aux).map_err(|_| "invalid_auxiliary_file_name")?;
            privacy.path_text("coff_file_auxiliary", file);
            let start = table_start + (index.0 + 1) * 18;
            let end = table_start + next * 18;
            let record = &b[start..end];
            if record.get(file.len()..).is_some_and(|bytes| bytes.iter().any(|&x| x != 0)) {
                privacy.unknown("coff_file_auxiliary_padding");
            }
            // A path-only record is audited separately, not copied into a relocation projection.
            field(&mut id, b"file-auxiliary");
        } else if aux == 1 && sym.has_aux_section() {
            let a = syms.aux_section(index).map_err(|_| "invalid_section_auxiliary")?;
            if owner.is_none() || a.reserved != 0 || a.selection.0 > 7 {
                return Err("invalid_section_auxiliary");
            }
            if a.selection == pe::IMAGE_COMDAT_SELECT_ASSOCIATIVE {
                let related = usize::from(a.number.get(LE)) | usize::from(a.high_number.get(LE)) << 16;
                if !(1..=section_count).contains(&related) || owner == Some(related) { return Err("invalid_comdat_owner"); }
                field(&mut id, &(related as u32).to_le_bytes());
            }
            field(&mut id, &[a.selection.0]);
            field(&mut id, &a.length.get(LE).to_le_bytes());
            field(&mut id, &a.number_of_relocations.get(LE).to_le_bytes());
            field(&mut id, &a.number_of_linenumbers.get(LE).to_le_bytes());
            field(&mut id, &a.check_sum.get(LE).to_le_bytes());
        } else if aux != 0 {
            privacy.unknown("other_coff_auxiliary");
            let start = table_start + (index.0 + 1) * 18;
            let end = table_start + next * 18;
            field(&mut id, &b[start..end]);
        }
        let id: [u8; 32] = id.finalize().into();
        field(&mut all_symbols, &(index.0 as u32).to_le_bytes());
        field(&mut all_symbols, &id);
        table[index.0] = Some((id, owner));

        let defined_code = |owner: Option<usize>| -> Audit<bool> {
            let Some(i) = owner else { return Ok(false); };
            let raw = file.coff_section_table().section(SectionIndex(i)).map_err(|_| "invalid_role_owner")?;
            Ok(raw.characteristics.get(LE).0 & 0x20 != 0 && sym.value() < raw.size_of_raw_data.get(LE))
        };
        if let Some(i) = expected.iter().position(|n| *n == name) {
            if role_defs[i] != 0 || class != pe::IMAGE_SYM_CLASS_EXTERNAL || !defined_code(owner)? {
                return Err("invalid_public_role");
            }
            role_defs[i] = 1;
        }
        if name.starts_with(MARKER_PREFIX.as_bytes()) {
            if !matches!(role, Role::Entry) || marker.as_bytes() != name || marker_defs != 0 ||
                class != pe::IMAGE_SYM_CLASS_EXTERNAL || !defined_code(owner)? || sym.value() != 0
            { return Err("different_entry_marker"); }
            marker_defs = 1;
        }
        if [b"fsrl".as_slice(), b"fsrw".as_slice(), b"wang_fs_root_trial_".as_slice(),
            b"wang_fs_root_retire_witness_".as_slice()].iter().any(|p| name.starts_with(p))
        { return Err("observation_role"); }
        if sym.section_number() == pe::IMAGE_SYM_UNDEFINED &&
            [pe::IMAGE_SYM_CLASS_EXTERNAL, pe::IMAGE_SYM_CLASS_WEAK_EXTERNAL].contains(&class)
        {
            external_undefined += 1;
            if let Some(i) = expected_anchors.iter().position(|x| *x == name) {
                if generated_anchors[i] != 0 || sym.value() != 0 || class != pe::IMAGE_SYM_CLASS_EXTERNAL {
                    return Err("invalid_generated_anchor");
                }
                generated_anchors[i] = 1;
            }
        }
    }
    if role_defs.contains(&0) || match role {
        Role::Entry => marker_defs != 1 || generated_anchors != [1, 1],
        Role::Stack => marker_defs != 0 || external_undefined != 0,
    } { return Err("missing_expected_roles"); }

    let mut projection = Sha256::new();
    let mut sections = Vec::with_capacity(section_count);
    let mut relocation_count = 0usize;
    for section in file.sections() {
        let raw = section.coff_section();
        let idx = section.index().0;
        let name = section.name_bytes().map_err(|_| "invalid_section_name")?;
        privacy.path_text("coff_section_name", name);
        let (label, include) = family(name);
        let flags = raw.characteristics.get(LE).0;
        let data = section.data().map_err(|_| "invalid_section_bytes")?;
        let declared_bytes = raw.size_of_raw_data.get(LE);
        if let Some((start, size)) = raw.coff_file_range() {
            if size != 0 {
                occupied.push(checked_range(start as usize, size as usize, b.len())?);
            } else if start as usize > b.len() {
                return Err("invalid_empty_section");
            }
        } else if raw.pointer_to_raw_data.get(LE) != 0 || (!data.is_empty()) ||
            (declared_bytes != 0 && flags & 0x80 == 0)
        {
            return Err("invalid_section_file_range");
        }
        let line_count = usize::from(raw.number_of_linenumbers.get(LE));
        if line_count != 0 {
            occupied.push(checked_range(raw.pointer_to_linenumbers.get(LE) as usize,
                line_count * 6, b.len())?);
            privacy.unknown("coff_line_records");
        }
        if flags & 0x0100_0000 != 0 { return Err("unsupported_coff_overflow_relocations"); }
        let rel = section.coff_relocations().map_err(|_| "invalid_relocation_table")?;
        if rel.len() != usize::from(raw.number_of_relocations.get(LE)) {
            return Err("relocation_count_mismatch");
        }
        relocation_count += rel.len();
        if relocation_count > 250_000 { return Err("relocation_limit"); }
        if !rel.is_empty() {
            occupied.push(checked_range(raw.pointer_to_relocations.get(LE) as usize,
                rel.len() * 10, b.len())?);
        }
        let mut edges = Sha256::new();
        for r in rel {
            let sym = SymbolIndex(r.symbol_table_index.get(LE) as usize);
            let Some(Some((id, owner))) = table.get(sym.0) else { return Err("relocation_not_primary_symbol"); };
            let ty = r.typ.get(LE).0;
            let width = match ty {
                1 => 8, 2..=9 | 11 => 4, 10 => 2, 12 => 1,
                _ => return Err("unsupported_amd64_relocation"),
            };
            let at = r.virtual_address.get(LE);
            checked_range(at as usize, width, data.len()).map_err(|_| "relocation_outside_section")?;
            field(&mut edges, &at.to_le_bytes());
            field(&mut edges, &ty.to_le_bytes());
            field(&mut edges, id);
            if include {
                if let Some(owner) = *owner {
                    let dst = file.section_by_index(SectionIndex(owner)).map_err(|_| "invalid_relocation_owner")?;
                    if !family(dst.name_bytes().map_err(|_| "invalid_relocation_owner_name")?).1 {
                        privacy.unknown("functional_reference_to_metadata");
                    }
                }
            }
        }
        match label {
            "codeview_symbols" => privacy.codeview(data)?,
            "codeview_types" => privacy.unknown("opaque_codeview_types"),
            "compiler_metadata" => privacy.unknown("opaque_compiler_metadata"),
            "unclassified" => privacy.unknown("unclassified_section"),
            "link_directives" => {
                privacy.path_text("coff_directives", data);
                if !data.is_empty() { privacy.unknown("unparsed_link_directives"); }
            }
            _ => {}
        }
        let data_hash: [u8; 32] = Sha256::digest(data).into();
        let edge_hash: [u8; 32] = edges.finalize().into();
        if include {
            field(&mut projection, name);
            field(&mut projection, &flags.to_le_bytes());
            field(&mut projection, &declared_bytes.to_le_bytes());
            field(&mut projection, &data_hash);
            field(&mut projection, &edge_hash);
        }
        sections.push(SectionReport {
            index: idx, family: label, declared_bytes, size: data.len(), flags,
            raw_sha256: digest_string(data_hash), relocation_count: rel.len(),
            relocation_sha256: digest_string(edge_hash),
        });
    }
    occupied.sort_unstable_by_key(|r| r.start);
    if occupied.windows(2).any(|w| w[0].end > w[1].start) { return Err("overlapping_coff_regions"); }
    if occupied.windows(2).any(|w| b[w[0].end..w[1].start].iter().any(|&x| x != 0)) {
        privacy.unknown("unclassified_nonzero_gap");
    }
    privacy.supplementary(b);
    Ok(Report {
        role: role.name(), machine: "amd64_coff", object_bytes: b.len(), object_sha256: sha(b),
        coff_timestamp: hdr.time_date_stamp.get(LE), sections, primary_symbols: primary_count,
        auxiliary_records: raw_count - primary_count, symbol_identities_sha256: format!("{:x}", all_symbols.finalize()),
        external_undefined, expected_public_roles: expected.iter().map(|s| std::str::from_utf8(s).expect("ASCII roles")).collect(),
        functional_projection_sha256: format!("{:x}", projection.finalize()), privacy,
        privacy_cleared: false, full_link_closure_verified: false,
    })
}

fn digest_string(bytes: [u8; 32]) -> String {
    use std::fmt::Write as _;
    let mut result = String::with_capacity(64);
    for b in bytes { let _ = write!(result, "{b:02x}"); }
    result
}

fn run() -> Audit<serde_json::Value> {
    let pair = input::read_pair()?;
    let entry = inspect(&pair.entry, Role::Entry, &pair.marker)?;
    let stack = inspect(&pair.stack, Role::Stack, &pair.marker)?;
    let verdict = if entry.privacy.positive() || stack.privacy.positive() { "positive_path_indicator" }
        else if entry.privacy.indeterminate() || stack.privacy.indeterminate() { "indeterminate" }
        else { "no_positive_in_examined_records_not_cleared" };
    Ok(serde_json::json!({
        "schema": SCHEMA, "structural_status": "bounded_readback",
        "privacy_status": verdict, "privacy_cleared": false, "release_eligible": false,
        "raw_digest_pair": [&entry.object_sha256, &stack.object_sha256],
        "receipt_sha256": pair.receipt_sha256, "entry": entry, "stack": stack
    }))
}

fn main() -> ExitCode {
    std::panic::set_hook(Box::new(|_| {}));
    let result = std::panic::catch_unwind(run).unwrap_or(Err("internal_audit_failure"));
    let (value, code) = match result {
        Ok(value) => {
            let code = if value["privacy_status"] == "no_positive_in_examined_records_not_cleared" { 0 } else { 3 };
            (value, code)
        },
        Err(reason) => (serde_json::json!({
            "schema": SCHEMA, "structural_status": "refused", "reason": reason,
            "privacy_status": "indeterminate", "privacy_cleared": false, "release_eligible": false
        }), 2),
    };
    let mut out = io::stdout().lock();
    if serde_json::to_writer(&mut out, &value).is_err() || out.write_all(b"\n").is_err() {
        ExitCode::from(2)
    } else { ExitCode::from(code) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_object_has_redacted_constant_error() {
        let marker = format!("{MARKER_PREFIX}{}", "a".repeat(64));
        assert!(matches!(inspect(b"private-trial-name", Role::Stack, &marker), Err("unsupported_object")));
    }

    #[test]
    fn parses_redacted_minimal_stack_report_fixture() {
        let mut b = vec![0u8; 104];
        b[0..2].copy_from_slice(&0x8664u16.to_le_bytes());
        b[2..4].copy_from_slice(&1u16.to_le_bytes());
        b[8..12].copy_from_slice(&64u32.to_le_bytes());
        b[12..16].copy_from_slice(&2u32.to_le_bytes());
        b[20..25].copy_from_slice(b".text");
        b[36..40].copy_from_slice(&4u32.to_le_bytes());
        b[40..44].copy_from_slice(&60u32.to_le_bytes());
        b[56..60].copy_from_slice(&0x6000_0020u32.to_le_bytes());
        for (at, name, value) in [(64, b"__chkstk".as_slice(), 0u32), (82, b"_chkstk".as_slice(), 1u32)] {
            b[at..at + name.len()].copy_from_slice(name);
            b[at + 8..at + 12].copy_from_slice(&value.to_le_bytes());
            b[at + 12..at + 14].copy_from_slice(&1u16.to_le_bytes());
            b[at + 16] = 2;
        }
        b[100..104].copy_from_slice(&4u32.to_le_bytes());
        let marker = format!("{MARKER_PREFIX}{}", "a".repeat(64));
        let decoded: serde_json::Value = serde_json::from_str(
            &serde_json::to_string(&inspect(&b, Role::Stack, &marker).expect("harmless structural fixture")).unwrap()
        ).unwrap();
        assert_eq!(decoded["expected_public_roles"], serde_json::json!(["__chkstk", "_chkstk"]));
        assert_eq!(decoded["privacy_cleared"], false);
        assert_eq!(decoded["full_link_closure_verified"], false);
    }

    #[test]
    fn known_metadata_never_changes_functional_family() {
        assert_eq!(family(b".drectve"), ("link_directives", true));
        assert_eq!(family(b".debug$S"), ("codeview_symbols", false));
        assert_eq!(family(b"private-name"), ("unclassified", true));
    }
}
