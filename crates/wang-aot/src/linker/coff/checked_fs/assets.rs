use super::{field, EntryKind, Hash, Pins, Digest, Sha256, ROLES};
use object::{
    Architecture, BinaryFormat, Object, ObjectKind, ObjectSection, ObjectSymbol, SectionKind,
    SymbolKind,
};

const ENTRY_PREFIX: &str = "wang_fs_root_input_v1_";
const TYPES_PREFIX: &str = "wang_types_input_v1_";
const FLAGS: &str = "/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_PRIVATE_FS_ROOT_ENTRY_V1=1 /DWANG_FS_ROOT_INPUT_MARKER=";
const LEDGER_FLAGS: &str = "/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_PRIVATE_FS_ROOT_ENTRY_V1=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_V1=1 /DWANG_FS_ROOT_LEDGER_INPUT_MARKER=";
const CANCEL_FLAGS: &str = "/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_PRIVATE_FS_ROOT_ENTRY_V1=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_V1=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2=1 /DWANG_FS_ROOT_LEDGER_INPUT_MARKER=";
const ABORT_FLAGS: &str = "/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_PRIVATE_FS_ROOT_ENTRY_V1=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_V1=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3=1 /DWANG_FS_ROOT_LEDGER_INPUT_MARKER=";
const PREBUILT: [&str; 3] = [
    "BC3581C61A49BEB5E027EC2A8F64155B7A9C465377DEB40617A86959C1AC972E",
    "EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942",
    "E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572",
];

// Include the selected TU's exact raw inputs (including EOLs). Neither
// a checkout path nor an object output filename participates. Prefix,
// selector and flags are part of the digest, not the digest itself.
macro_rules! sources {
    ($($name:literal),+ $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../", $name)) as &[u8])),+]
    };
}
const ENTRY_INPUTS: &[(&str, &[u8])] = sources![
    "runtime.c", "fs_root/kernel.inc", "deadline_queue.inc",
    "fs_root/types.inc", "fs_root/executor.inc", "fs_root/graph.inc",
    "fs_root/turn.inc", "fs_root/service.inc", "fs_root_authority.inc",
    "fs_root/exit.inc", "fs_root/terminal.inc", "fs_root/invoke.inc",
    "fs_root/receiver.inc", "fs_root/entry.inc", "fs_root/deadline.inc",
    "clock_us.h", "plugin_windows.inc", "fs_root/startup.inc",
];
const LEDGER_ONLY: &[(&str, &[u8])] = sources!["fs_root/ledger.inc"];
const TYPES_INPUTS: &[(&str, &[u8])] = sources![
    "runtime_types.c", "bytes_runtime.inc", "compress_runtime.inc",
    "json_parse.inc", "ownership_runtime.inc", "server_runtime.inc",
];

fn marker(mut h: Sha256, prefix: &str, files: &[(&str, &[u8])]) -> String {
    for &(name, bytes) in files {
        field(&mut h, name.as_bytes());
        field(&mut h, bytes);
    }
    format!("{prefix}{:x}", h.finalize())
}

pub(super) fn entry_marker() -> String {
    let mut h = Sha256::new();
    field(&mut h, ENTRY_PREFIX.as_bytes());
    field(&mut h, FLAGS.as_bytes());
    marker(h, ENTRY_PREFIX, ENTRY_INPUTS)
}

// No environment switch. The caller is one of four distinct ignored
// link-only tests. Keep ordinary ENTRY's 18-file recipe untouched.
pub(super) fn selected_marker(kind: EntryKind) -> String {
    let flags = match kind {
        EntryKind::Ordinary => return entry_marker(),
        EntryKind::Ledger => LEDGER_FLAGS,
        EntryKind::LedgerCancel => CANCEL_FLAGS,
        EntryKind::LedgerAbort => ABORT_FLAGS,
    };
    let mut h = Sha256::new();
    field(&mut h, ENTRY_PREFIX.as_bytes());
    field(&mut h, flags.as_bytes());
    for &(name, bytes) in ENTRY_INPUTS {
        field(&mut h, name.as_bytes());
        field(&mut h, bytes);
    }
    marker(h, ENTRY_PREFIX, LEDGER_ONLY)
}

fn types_marker() -> Result<String, String> {
    let list = include_str!("../../../../build_support/windows_types.inputs");
    if !list.lines().eq(TYPES_INPUTS.iter().map(|&(name, _)| name)) {
        return Err("checked FS Types input list changed".into());
    }
    Ok(marker(Sha256::new(), TYPES_PREFIX, TYPES_INPUTS))
}

pub(super) fn bind(h: &mut Sha256, name: &str, data: &[u8]) {
    field(h, name.as_bytes());
    field(h, &(data.len() as u64).to_le_bytes());
    field(h, &Sha256::digest(data));
}

pub(super) fn authenticate(
    pins: &Pins, runtime: [&[u8]; 5], h: &mut Sha256,
) -> Result<(), String> {
    let [entry, stack, types, sync, log] = runtime;
    if pins.entry == pins.stack || pins.entry == [0; 32] || pins.stack == [0; 32] {
        return Err("missing independent checked FS/stack measurements".into());
    }
    for (i, bytes) in runtime.into_iter().enumerate() {
        let digest: Hash = Sha256::digest(bytes).into();
        let ok = match i {
            0 => digest == pins.entry,
            1 => digest == pins.stack,
            _ => format!("{:x}", Sha256::digest(bytes)).eq_ignore_ascii_case(PREBUILT[i - 2]),
        };
        if bytes.is_empty() || !ok {
            return Err(format!("wrong {} bytes for checked FS", ROLES[i + 1]));
        }
        bind(h, ROLES[i + 1], bytes);
    }
    let fs = selected_marker(pins.kind);
    let ty = types_marker()?;
    field(h, fs.as_bytes());
    field(h, ty.as_bytes());
    bind(h, "chkstk.asm", include_bytes!("../../../chkstk.asm"));
    // Sync and Log have NO source-marker convention; require pinned
    // byte identity and actual symbol ownership, not invented markers.
    let mut required = super::closure::HOOKS.to_vec();
    required.extend(["mainCRTStartup", "wang_hex_encode"]);
    validate(entry, &required, Some(&fs))?;
    validate(stack, &["__chkstk", "_chkstk"], None)?;
    validate(types, &["wang_hex_decode", "wang_str_concat_imm"], Some(&ty))?;
    validate(sync, &["syncrt_mutex_new"], None)?;
    validate(log, &["wang_log_set_clock"], None)?;
    Ok(())
}

// Inspect definitions including unreferenced COMDATs: a dormant, stale
// or second marker must not be hidden by reachability pruning. The
// assembler's second public spelling is a code label, not a C function.
fn validate<'a>(bytes: &[u8], expected: &[&'a str], marker: Option<&'a str>) -> Result<(), String> {
    let file = object::File::parse(bytes).map_err(|e| e.to_string())?;
    if file.format() != BinaryFormat::Coff || file.architecture() != Architecture::X86_64
        || file.kind() != ObjectKind::Relocatable
    {
        return Err("expected an AMD64 COFF object".into());
    }
    let mut need = expected.to_vec();
    need.extend(marker);
    for s in file.symbols() {
        let raw = s.name_bytes().map_err(|e| e.to_string())?;
        let mark = raw.starts_with(ENTRY_PREFIX.as_bytes()) || raw.starts_with(TYPES_PREFIX.as_bytes());
        if !mark && !expected.iter().any(|n| raw == n.as_bytes()) {
            continue;
        }
        let i = need.iter().position(|n| raw == n.as_bytes())
            .ok_or("unexpected or duplicate checked FS marker/owner")?;
        let func = matches!(need[i], "__chkstk" | "_chkstk") || s.kind() == SymbolKind::Text;
        let sec = s.section_index().and_then(|i| file.section_by_index(i).ok())
            .ok_or("missing checked FS code contribution")?;
        if !func || s.is_weak() || !s.is_global() || !s.is_definition()
            || sec.kind() != SectionKind::Text || s.address().checked_sub(sec.address())
                .is_none_or(|offset| offset >= sec.size())
        {
            return Err(format!("not a strong checked FS code symbol: {}", need[i]));
        }
        need.swap_remove(i);
    }
    if !need.is_empty() { return Err(format!("missing checked FS symbols: {need:?}")); }
    Ok(())
}
