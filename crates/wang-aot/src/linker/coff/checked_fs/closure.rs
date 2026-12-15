//! Policy over the real self-linker's retained contributions. This is
//! not a second GC, a count of all raw UNDEFs or an execution receipt.
use super::{map_section, parse_coff, reach, ObjIn, CODE, FS, LOG, ROLES, STACK, SYNC, TYPES};
use std::collections::BTreeSet;

type Part = (usize, usize);

#[derive(Debug)]
pub(super) struct Evidence {
    pub retained: BTreeSet<Part>,
    pub entries: BTreeSet<String>,
    pub externals: BTreeSet<String>,
    pub code_edges: BTreeSet<String>,
}

const IMAGE: &str = "wang_fs_root_image_v1";
pub(super) const HOOKS: [&str; 7] = [
    "wang_fs_root_run_v1", "wang_fs_root_after_v1", "wang_fs_root_observe_v1",
    "wang_fs_root_cancel_v1", "wang_fs_root_body_fault_v1", "wang_fs_root_worker_stop_v1",
    "wang_fs_root_worker_fault_v1",
];

fn support(name: &str) -> Option<usize> {
    match name {
        "__chkstk" | "_chkstk" => Some(STACK),
        "wang_str_concat_imm" => Some(TYPES),
        // println_int can itself call these FS scalar formatting helpers.
        "wang_println_int" | "wang_println_str" | "wang_print_str" | "wang_str_from_int"
        | "wang_str_new" | "wang_rt_free_str" | "wang_rt_alloc" | "wang_rt_free" => Some(FS),
        _ if HOOKS.contains(&name) => Some(FS),
        _ => None,
    }
}

fn allowed_external(name: &str) -> bool {
    matches!(name,
        "VirtualAlloc" | "VirtualFree" | "InitializeCriticalSection" | "EnterCriticalSection"
        | "LeaveCriticalSection" | "GetLastError" | "AcquireSRWLockExclusive"
        | "ReleaseSRWLockExclusive" | "WakeAllConditionVariable" | "CreateThread"
        | "CloseHandle" | "TlsAlloc" | "TlsSetValue" | "TlsGetValue" | "CreateEventA"
        | "SetEvent" | "WaitForSingleObject" | "GetTickCount64" | "GetCurrentThreadId"
        | "GetStdHandle" | "WriteFile" | "GetEnvironmentVariableA" | "Sleep" | "ExitProcess"
    ) || matches!(name, "memcpy" | "memmove" | "memset" | "memcmp")
        && super::super::builtin_stub(name).is_some()
}

// Require one strong external owner, not merely GC's first provider.
// Include dormant duplicates in that check. Packed unwind splitting
// never moves a text or rdata contribution.
fn owner(objs: &[ObjIn], name: &str, at: usize, kind: &str) -> Result<Part, String> {
    let mut owner = None;
    for (oi, obj) in objs.iter().enumerate() {
        for s in obj.symbols.iter().flatten().filter(|s| s.name == name) {
            if s.class == 2 && s.section == 0 && s.value == 0 {
                continue;
            }
            if s.class != 2 || s.section <= 0 || at != oi || owner.is_some() {
                return Err(format!("ambiguous checked FS owner: {name}"));
            }
            let si = s.section as usize - 1;
            let section = obj.sections.get(si).ok_or("checked FS section out of range")?;
            if map_section(&section.name) != Some(kind) || s.value as usize >= section.data.len() {
                return Err(format!("misplaced checked FS owner: {name}"));
            }
            owner = Some((oi, si));
        }
    }
    owner.ok_or_else(|| format!("missing checked FS owner: {name}"))
}

// The shared scalar plan check can survive inlining. It is NOT a
// provider, an import, or a reason to retain a section. Authenticate
// against the same pinned ENTRY bytes, including dormant aliases.
const VALIDATOR: &str = "wang_resume_valid_plan";
fn validator_part(objs: &[ObjIn], entry: &[u8]) -> Result<Option<Part>, String> {
    use object::{Object, ObjectSection, ObjectSymbol, SectionIndex, SectionKind, SymbolKind};

    let mut part = None;
    for (oi, obj) in objs.iter().enumerate() {
        for s in obj.symbols.iter().flatten().filter(|s| s.name == VALIDATOR) {
            if oi != FS || s.class != 3 || s.section <= 0 || s.value != 0 || part.is_some() {
                return Err("invalid or ambiguous local FS validator".into());
            }
            part = Some((oi, s.section as usize - 1));
        }
    }
    let Some((oi, si)) = part else { return Ok(None) };
    let sec = objs[oi].sections.get(si).ok_or("missing local FS validator section")?;
    if map_section(&sec.name) != Some(".text") || sec.parent.is_some()
        || sec.data.is_empty() || !sec.relocs.is_empty()
    {
        return Err("invalid local FS validator contribution".into());
    }

    // SymIn omits COFF types. Distinguish the actual local function from
    // its section metadata, with no extra definitions, labels or data.
    let file = object::File::parse(entry).map_err(|e| e.to_string())?;
    let index = SectionIndex(si + 1);
    let code = file.section_by_index(index).map_err(|e| e.to_string())?;
    if code.kind() != SectionKind::Text {
        return Err("local FS validator is not code".into());
    }
    let (mut function, mut metadata) = (false, false);
    for s in file.symbols().filter(|s| s.section_index() == Some(index)) {
        let name = s.name_bytes().map_err(|e| e.to_string())?;
        if !s.is_local() || s.address() != code.address() {
            return Err("misplaced local FS validator symbol".into());
        }
        match s.kind() {
            SymbolKind::Text if !function && s.is_definition() && name == VALIDATOR.as_bytes() => {
                function = true;
            }
            SymbolKind::Section if !metadata && name == sec.name.as_bytes() => metadata = true,
            _ => return Err("shared local FS validator section".into()),
        }
    }
    if !function || !metadata { return Err("incomplete local FS validator section".into()); }
    Ok(part)
}

fn retained_text(name: &str, class: u8, oi: usize) -> bool {
    if name.starts_with("fsrw") {
        return cfg!(wang_private_fs_root_retire_witness) && class == 3 && oi == FS;
    }
    // Legacy static helpers can be inside an otherwise innocuous
    // contribution. No synchronous wait, fatal bridge or old scheduler.
    if name.starts_with("fs_task_") || name.starts_with("fs_resume_")
        || name.starts_with("fs_channel_wait") || name.starts_with("fs_deadline_")
        || matches!(name, "ptr_exit" | "fs_clock_unavailable" | "fs_cur_task")
    {
        return false;
    }
    if name.starts_with("wang_") {
        return class == 2 && support(name) == Some(oi)
            || class == 3 && matches!(name, "wang_strlen" | "wang_memset" | "wang_memcpy"
                | "wang_deadline_push" | "wang_deadline_unlink" | "wang_resume_selected_slot");
    }
    true
}

pub(super) fn preflight(bytes: &[&[u8]; 6]) -> Result<Evidence, String> {
    let mut objs = bytes.iter().zip(ROLES).map(|(data, role)| parse_coff(data, role))
        .collect::<Result<Vec<_>, _>>()?;
    let startup = owner(&objs, "mainCRTStartup", FS, ".text")?;
    owner(&objs, "main", CODE, ".text")?;
    owner(&objs, IMAGE, CODE, ".rdata")?;
    for name in HOOKS { owner(&objs, name, FS, ".text")?; }
    for (oi, name) in [(FS, "wang_hex_encode"), (TYPES, "wang_hex_decode"),
        (SYNC, "syncrt_mutex_new"), (LOG, "wang_log_set_clock"),
        (STACK, "__chkstk"), (STACK, "_chkstk")]
    {
        owner(&objs, name, oi, ".text")?;
    }

    let validator = validator_part(&objs, bytes[FS])?;
    let plan = reach::plan(&mut objs)?;
    for name in &plan.externals {
        if !allowed_external(name) {
            return Err(format!("unexpected checked FS external: {name}"));
        }
    }
    for name in ["CreateThread", "WaitForSingleObject", "CloseHandle", "GetCurrentThreadId",
        "TlsGetValue", "TlsSetValue", "SetEvent", "ExitProcess"]
    {
        if !plan.externals.contains(name) { return Err(format!("missing Win64 edge: {name}")); }
    }

    let mut required = BTreeSet::from(["main", IMAGE, "ExitProcess"]);
    let mut edges = BTreeSet::new();
    for (oi, obj) in objs.iter().enumerate() {
        if oi == CODE { continue; } // The emitter already checked the generated four roles.
        for s in obj.symbols.iter().flatten().filter(|s| s.section > 0) {
            let si = s.section as usize - 1;
            if plan.live.contains(&(oi, si)) && map_section(&obj.sections[si].name) == Some(".text")
                && !retained_text(&s.name, s.class, oi)
            {
                if s.name == VALIDATOR && validator == Some((oi, si)) { continue; }
                return Err(format!("disallowed retained support: {}", s.name));
            }
        }
    }
    let retained: BTreeSet<_> = plan.live.into_iter().collect();
    for &(oi, si) in &retained {
        if oi == SYNC || oi == LOG { return Err("unexpected sync/log dependency".into()); }
        let obj = &objs[oi];
        let section = &obj.sections[si];
        let text = map_section(&section.name) == Some(".text");
        for r in &section.relocs {
            let s = obj.symbols.get(r.sym as usize).and_then(Option::as_ref)
                .ok_or("invalid checked FS relocation")?;
            let name = s.name.as_str();
            if name == "ExitProcess" && (!text || (oi, si) != startup) {
                return Err("checked FS exit outside startup".into());
            }
            if text && oi == FS { required.remove(name); }
            // The self-linker binds __ImageBase to RVA 0, never to a
            // callable provider. Only a pinned support TU can need this.
            if name == "__ImageBase" && oi != CODE { continue; }
            if s.class != 2 || s.section != 0 || plan.externals.contains(name) { continue; }
            let to = match name {
                "main" | IMAGE if oi == FS => CODE,
                _ => support(name).ok_or_else(|| format!("unexpected checked FS edge: {name}"))?,
            };
            let at = owner(&objs, name, to, if name == IMAGE { ".rdata" } else { ".text" })?;
            if !retained.contains(&at) { return Err(format!("discarded provider for {name}")); }
            if text && oi == CODE { edges.insert(name.to_owned()); }
        }
    }
    if !required.is_empty() { return Err(format!("missing FS startup edges: {required:?}")); }
    for name in [HOOKS[0], HOOKS[1], HOOKS[2], HOOKS[5]] {
        if !edges.contains(name) { return Err(format!("missing generated FS edge: {name}")); }
    }
    Ok(Evidence {
        retained,
        entries: plan.stats.kept_entries, externals: plan.externals, code_edges: edges,
    })
}
