//! Reachability for this linker's closed input set (one generated object
//! plus the freestanding runtime). Never treat undefined declarations as
//! roots. A relocation in a discarded chunk has no effect on the image.
use super::{map_section, ObjIn, SectionIn, SymIn};
use crate::PeRuntimeSections;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

#[cfg(test)]
mod tests;

type Part = (usize, usize);

pub(super) struct Plan {
    pub live: HashSet<Part>,
    pub externals: BTreeSet<String>,
    pub stats: PeRuntimeSections,
}

// A reverse edge from a function retains its own unwind row. A real
// relocation to the table can use an arbitrary addend and needs every row.
// Keep the original section intact until the live graph tells us which.
#[derive(Clone, Copy)]
enum Edge {
    Section(Part),
    UnwindRow(Part, usize),
}

fn packed_rows(sec: &SectionIn) -> Vec<SectionIn> {
    let mut rows: Vec<_> = sec.data.chunks_exact(12).map(|row| SectionIn {
        name: ".pdata".into(), chars: sec.chars, parent: None, data: row.to_vec(), relocs: Vec::new(),
        vsize: 0, declared: 12, span: 0, align: 4,
    }).collect();
    for r in &sec.relocs {
        rows[(r.offset / 12) as usize].relocs.push(super::RelIn {
            offset: r.offset % 12, sym: r.sym, typ: r.typ,
        });
    }
    rows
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

#[cfg(test)]
fn plan(objs: &mut [ObjIn]) -> Result<Plan, String> {
    plan_for(objs, "mainCRTStartup")
}

pub(super) fn plan_for(objs: &mut [ObjIn], startup: &str) -> Result<Plan, String> {
    let mut packed = BTreeMap::new();
    let mut providers = HashMap::new();
    let mut queue = VecDeque::new();
    let mut children: HashMap<Part, Vec<Edge>> = HashMap::new();
    for (oi, obj) in objs.iter().enumerate() {
        for sym in obj.symbols.iter().flatten() {
            if sym.section > 0 && sym.class == 2 && !sym.name.is_empty() && sym.name != "__ImageBase" {
                providers.entry(sym.name.as_str()).or_insert((oi, sym.section as usize - 1));
            }
        }
    }
    queue.push_back(Edge::Section(*providers.get(startup)
        .ok_or_else(|| format!("runtime entry `{startup}` not found"))?));
    for (oi, obj) in objs.iter().enumerate() {
        let parents: HashSet<_> = obj.sections.iter().filter_map(|sec| sec.parent).collect();
        for (si, sec) in obj.sections.iter().enumerate() {
            let Some(name) = map_section(&sec.name) else { continue };
            if oi != 0 && name == ".pdata" && !sec.data.is_empty()
                && (sec.data.len() % 12 != 0 || sec.relocs.iter().any(|r| r.offset as usize >= sec.data.len()))
            {
                return Err(format!("object `{}`: invalid .pdata record span", obj.label));
            }
            if oi == 0 {
                // Cranelift already selected user functions, global storage,
                // initializer data and task thunks. Preserve that contract.
                queue.push_back(Edge::Section((oi, si)));
            } else if let Some(parent) = sec.parent {
                children.entry((oi, parent)).or_default().push(Edge::Section((oi, si)));
            } else if name == ".pdata" && !sec.data.is_empty() {
                // An unwind record points TO its code, not vice versa. Make
                // this a reverse edge without rooting all runtime functions.
                let split = sec.data.len() > 12 && !parents.contains(&si);
                if split { packed.insert((oi, si), packed_rows(sec)); }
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
                    let edge = if split {
                        Edge::UnwindRow((oi, si), (r.offset / 12) as usize)
                    } else {
                        Edge::Section((oi, si))
                    };
                    children.entry(owner).or_default().push(edge);
                    owners.insert(r.offset / 12);
                }
                if owners.len() != sec.data.len() / 12 {
                    return Err(format!("object `{}`: .pdata missing a BeginAddress relocation", obj.label));
                }
            }
        }
    }

    let mut live = HashSet::new();
    let mut live_rows = HashSet::new();
    let mut externals = BTreeSet::new();
    while let Some(edge) = queue.pop_front() {
        let ((oi, si), sec) = match edge {
            Edge::Section(part @ (oi, si)) => {
                if !live.insert(part) { continue; }
                let obj = &objs[oi];
                let sec = obj.sections.get(si).filter(|s| map_section(&s.name).is_some())
                    .ok_or_else(|| format!("object `{}`: reference to unmapped section {}", obj.label, si + 1))?;
                (part, sec)
            }
            Edge::UnwindRow(part, row) => {
                if live.contains(&part) || !live_rows.insert((part, row)) { continue; }
                (part, &packed[&part][row])
            }
        };
        let obj = &objs[oi];
        if let Some(parent) = sec.parent { queue.push_back(Edge::Section((oi, parent))); }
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
                queue.push_back(Edge::Section(next));
            } else if sym.section == 0 && sym.class == 2 && !sym.name.is_empty() {
                externals.insert(sym.name.clone());
            } else {
                return Err(format!("object `{}`: cannot resolve `{}` in section {}", obj.label, sym.name, sym.section));
            }
        }
    }
    // Only unaddressed tables can be split. Reuse their original slot for
    // row zero and append the rest in input order: COFF indices stay valid.
    for (part @ (oi, si), rows) in packed {
        if live.contains(&part) { continue; }
        let sections = &mut objs[oi].sections;
        for (row, section) in rows.into_iter().enumerate() {
            let index = if row == 0 {
                sections[si] = section;
                si
            } else {
                sections.push(section);
                sections.len() - 1
            };
            if live_rows.contains(&(part, row)) { live.insert((oi, index)); }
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
