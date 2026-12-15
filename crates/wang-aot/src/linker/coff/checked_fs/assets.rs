use super::{field, Hash, Digest, Sha256, ROLES};
use object::{
    Architecture, BinaryFormat, Object, ObjectKind, ObjectSection, ObjectSymbol, SectionKind,
    SymbolKind,
};

const ENTRY_PREFIX: &str = "wang_fs_root_input_v1_";
const RETIRE_WITNESS_PREFIX: &str = "wang_fs_root_retire_witness_input_v1_";
const TYPES_PREFIX: &str = "wang_types_input_v1_";
#[cfg(not(wang_private_fs_root_retire_witness))]
const FLAGS: &str = "/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_FS_ROOT_ENTRY_V1=1 /DWANG_FS_ROOT_INPUT_MARKER=";
#[cfg(wang_private_fs_root_retire_witness)]
const FLAGS: &str = "/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_FS_ROOT_ENTRY_V1=1 /DWANG_PRIVATE_FS_ROOT_RETIRE_WITNESS_V1=1 /DWANG_FS_ROOT_INPUT_MARKER=";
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
    let prefix = if cfg!(wang_private_fs_root_retire_witness) { RETIRE_WITNESS_PREFIX } else { ENTRY_PREFIX };
    field(&mut h, prefix.as_bytes());
    field(&mut h, FLAGS.as_bytes());
    #[cfg(wang_private_fs_root_retire_witness)]
    {
        let raw = sources!["fs_root/retire_witness.inc"];
        let all = [ENTRY_INPUTS, raw].concat();
        return marker(h, prefix, &all);
    }
    #[cfg(not(wang_private_fs_root_retire_witness))]
    { marker(h, prefix, ENTRY_INPUTS) }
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
    pins: &[Hash; 6], runtime: [&[u8]; 5], h: &mut Sha256,
) -> Result<(), String> {
    let [entry, stack, types, sync, log] = runtime;
    if pins[0] == pins[1] || pins.contains(&[0; 32]) {
        return Err("missing independent checked FS/stack measurements".into());
    }
    for (i, bytes) in runtime.into_iter().enumerate() {
        let digest: Hash = Sha256::digest(bytes).into();
        if bytes.is_empty() || digest != pins[i] {
            return Err(format!("wrong {} bytes for checked FS", ROLES[i + 1]));
        }
        bind(h, ROLES[i + 1], bytes);
    }
    let fs = entry_marker();
    let ty = types_marker()?;
    field(h, fs.as_bytes());
    field(h, ty.as_bytes());
    let asm = include_bytes!("../../../chkstk.asm");
    let asm_hash: Hash = Sha256::digest(asm).into();
    if asm_hash != pins[5] {
        return Err("checked FS assembler source and release receipt differ".into());
    }
    bind(h, "chkstk.asm", asm);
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
        if raw.starts_with(b"fsrl") || raw.starts_with(b"wang_fs_root_trial_") {
            return Err("unexpected validation instrumentation in checked FS".into());
        }
        if raw.starts_with(b"fsrw") && !(cfg!(wang_private_fs_root_retire_witness)
            && marker.is_some_and(|m| m.starts_with(RETIRE_WITNESS_PREFIX)) && s.is_local() && s.is_definition())
        {
            return Err("unexpected or nonlocal root retirement witness contribution".into());
        }
        let mark = raw.starts_with(ENTRY_PREFIX.as_bytes()) || raw.starts_with(TYPES_PREFIX.as_bytes())
            || raw.starts_with(RETIRE_WITNESS_PREFIX.as_bytes());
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
