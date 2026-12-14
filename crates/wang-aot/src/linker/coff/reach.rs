//! Reachability for this linker's closed input set (one generated object
//! plus the freestanding runtime). Never treat undefined declarations as
//! roots. A relocation in a discarded chunk has no effect on the image.
use super::{map_section, ObjIn, SectionIn, SymIn};
use crate::PeRuntimeSections;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

#[cfg(test)]
mod tests;

type Part = (usize, usize);

pub(super) struct Plan {
    pub live: HashSet<Part>,
    pub externals: BTreeSet<String>,
    pub stats: PeRuntimeSections,
}

// Some producers pack several RUNTIME_FUNCTION records into one unassociated
// .pdata contribution instead of emitting a COMDAT per function. Split only
// tables without incoming references: all original COFF indices stay valid.
fn unpack_pdata(obj: &mut ObjIn) -> Result<(), String> {
    let mut addressed = HashSet::new();
    for sec in &obj.sections {
        if let Some(parent) = sec.parent { addressed.insert(parent); }
        if map_section(&sec.name).is_none() { continue; }
        for r in &sec.relocs {
            if let Some(Some(sym)) = obj.symbols.get(r.sym as usize) {
                if sym.section > 0 { addressed.insert(sym.section as usize - 1); }
            }
        }
    }
    for sym in obj.symbols.iter().flatten() {
        if sym.class == 2 && sym.section > 0 { addressed.insert(sym.section as usize - 1); }
    }
    let mut extra = Vec::new();
    for (si, sec) in obj.sections.iter_mut().enumerate() {
        if map_section(&sec.name) != Some(".pdata") || sec.data.is_empty() { continue; }
        if sec.data.len() % 12 != 0 || sec.relocs.iter().any(|r| r.offset as usize >= sec.data.len()) {
            return Err(format!("object `{}`: invalid .pdata record span", obj.label));
        }
        if sec.parent.is_some() || sec.data.len() == 12 || addressed.contains(&si) { continue; }
        let mut data = sec.data.split_off(12);
        let mut relocs = std::mem::take(&mut sec.relocs);
        let start = extra.len();
        for row in data.chunks_exact_mut(12) {
            extra.push(SectionIn {
                name: ".pdata".into(), parent: None, data: row.to_vec(), relocs: Vec::new(),
                vsize: 0, declared: 12, span: 0, align: 4,
            });
        }
        sec.declared = 12;
        for mut r in relocs.drain(..) {
            let record = (r.offset / 12) as usize;
            r.offset %= 12;
            if record == 0 { sec.relocs.push(r); }
            else { extra[start + record - 1].relocs.push(r); }
        }
    }
    obj.sections.extend(extra);
    Ok(())
}

fn symbol(obj: &ObjIn, index: u32) -> Result<&SymIn, String> {
    obj.symbols.get(index as usize).and_then(Option::as_ref)
        .ok_or_else(|| format!("object `{}`: invalid relocation symbol {index}", obj.label))
}

// COFF local offsets are relative to the defining contribution. Externals
// (even a definition in a later copy of a COMDAT) bind to the first provider.
fn target(oi: usize, sym: &SymIn, providers: &HashMap<&str, Part>) -> Option<Part> {
    if sym.class == 2 && !sym.name.is_empty() {
        providers.get(sym.name.as_str()).copied()
    } else if sym.section > 0 {
        Some((oi, sym.section as usize - 1))
    } else {
        None
    }
}

pub(super) fn plan(objs: &mut [ObjIn]) -> Result<Plan, String> {
    for obj in objs.iter_mut().skip(1) { unpack_pdata(obj)?; }
    let mut providers = HashMap::new();
    let mut queue = VecDeque::new();
    let mut children: HashMap<Part, Vec<Part>> = HashMap::new();
    for (oi, obj) in objs.iter().enumerate() {
        for sym in obj.symbols.iter().flatten() {
            if sym.section > 0 && sym.class == 2 && !sym.name.is_empty() && sym.name != "__ImageBase" {
                providers.entry(sym.name.as_str()).or_insert((oi, sym.section as usize - 1));
            }
        }
    }
    queue.push_back(*providers.get("mainCRTStartup")
        .ok_or("runtime entry `mainCRTStartup` not found")?);
    for (oi, obj) in objs.iter().enumerate() {
        for (si, sec) in obj.sections.iter().enumerate() {
            let Some(name) = map_section(&sec.name) else { continue };
            if oi == 0 {
                // Cranelift already selected user functions, global storage,
                // initializer data and task thunks. Preserve that contract.
                queue.push_back((oi, si));
            } else if let Some(parent) = sec.parent {
                children.entry((oi, parent)).or_default().push((oi, si));
            } else if name == ".pdata" && !sec.data.is_empty() {
                // An unwind record points TO its code, not vice versa. Make
                // this a reverse edge without rooting all runtime functions.
                let mut owners = HashSet::new();
                for r in sec.relocs.iter().filter(|r| r.offset % 12 == 0) {
                    let sym = symbol(obj, r.sym)?;
                    // Preserve the identity of a duplicate contribution so
                    // its table isn't attached to a different object's code.
                    let owner = if sym.section > 0 { (oi, sym.section as usize - 1) }
                        else { target(oi, sym, &providers).ok_or("missing .pdata function")? };
                    if objs[owner.0].sections.get(owner.1).and_then(|s| map_section(&s.name)) != Some(".text") {
                        return Err(format!("object `{}`: invalid .pdata code owner", obj.label));
                    }
                    children.entry(owner).or_default().push((oi, si));
                    owners.insert(r.offset / 12);
                }
                if owners.len() != sec.data.len() / 12 {
                    return Err(format!("object `{}`: .pdata missing a BeginAddress relocation", obj.label));
                }
            }
        }
    }

    let mut live = HashSet::new();
    let mut externals = BTreeSet::new();
    while let Some((oi, si)) = queue.pop_front() {
        if !live.insert((oi, si)) { continue; }
        let obj = &objs[oi];
        let sec = obj.sections.get(si).filter(|s| map_section(&s.name).is_some())
            .ok_or_else(|| format!("object `{}`: reference to unmapped section {}", obj.label, si + 1))?;
        if let Some(parent) = sec.parent { queue.push_back((oi, parent)); }
        if let Some(dependents) = children.get(&(oi, si)) {
            queue.extend(dependents.iter().copied());
        }
        for r in &sec.relocs {
            // After compaction, checking the merged output alone would allow
            // a bad input offset to patch a different live contribution.
            let width = super::relocation_width(r.typ)?;
            if (r.offset as usize).checked_add(width).is_none_or(|end| end > sec.data.len()) {
                return Err(format!(
                    "object `{}`: relocation at {} overruns input section `{}`",
                    obj.label, r.offset, sec.name
                ));
            }
            let sym = symbol(obj, r.sym)?;
            if sym.name == "__ImageBase" { continue; }
            if let Some(next) = target(oi, sym, &providers) {
                queue.push_back(next);
            } else if sym.section == 0 && sym.class == 2 && !sym.name.is_empty() {
                externals.insert(sym.name.clone());
            } else {
                return Err(format!("object `{}`: cannot resolve `{}` in section {}", obj.label, sym.name, sym.section));
            }
        }
    }
    let mut stats = PeRuntimeSections::default();
    for (oi, obj) in objs.iter().enumerate().skip(1) {
        for (si, sec) in obj.sections.iter().enumerate() {
            if map_section(&sec.name).is_none() { continue; }
            if live.contains(&(oi, si)) {
                stats.kept_chunks += 1;
                stats.kept_raw_bytes += sec.data.len() as u64;
            } else {
                stats.omitted_chunks += 1;
                stats.omitted_raw_bytes += sec.data.len() as u64;
            }
        }
        for sym in obj.symbols.iter().flatten() {
            if sym.class == 2 && sym.section > 0 && sym.name.starts_with("wang_") {
                let si = sym.section as usize - 1;
                if live.contains(&(oi, si)) && map_section(&obj.sections[si].name) == Some(".text") {
                    stats.kept_entries.insert(sym.name.clone());
                }
            }
        }
    }
    Ok(Plan { live, externals, stats })
}
