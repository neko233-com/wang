//! Evidence for a specific native build. Never infer linker garbage
//! collection from the source graph or the absence of a debug symbol.
use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::Path;

use object::{BinaryFormat, File, NameOrOrdinal, Object, ObjectSection, ObjectSymbol, RelocationTarget};
use serde_json::{json, Value};
use wang_aot::{NativeBuild, RetainedBy};
use wang_core::driver::Build;

fn basename(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn normalize(format: BinaryFormat, name: &str) -> &str {
    if format == BinaryFormat::MachO {
        name.strip_prefix('_').unwrap_or(name)
    } else {
        name
    }
}

fn definitions(file: &File<'_>) -> BTreeSet<String> {
    file.symbols().chain(file.dynamic_symbols())
        .filter(|s| s.is_definition())
        .filter_map(|s| s.name().ok())
        .map(|name| normalize(file.format(), name))
        .filter(|name| name.starts_with("wang_"))
        .map(str::to_owned)
        .collect()
}

fn sections(file: &File<'_>) -> Vec<Value> {
    file.sections().map(|section| json!({
        "name": section.name().ok(),
        "size": section.size(),
        "file_bytes": section.file_range().map(|(_, length)| length),
    })).collect()
}

fn externals(file: &File<'_>) -> object::Result<(BTreeSet<String>, BTreeSet<String>)> {
    let mut declared = BTreeSet::new();
    let mut referenced = BTreeSet::new();
    for sym in file.symbols().filter(|s| s.is_undefined()) {
        let name = sym.name()?;
        if !name.is_empty() {
            declared.insert(normalize(file.format(), name).to_owned());
        }
    }
    for section in file.sections() {
        for (_, reloc) in section.relocations() {
            if let RelocationTarget::Symbol(index) = reloc.target() {
                let sym = file.symbol_by_index(index)?;
                if sym.is_undefined() {
                    let name = sym.name()?;
                    if !name.is_empty() {
                        referenced.insert(normalize(file.format(), name).to_owned());
                    }
                }
            }
        }
    }
    Ok((declared, referenced))
}

fn image_imports(file: &File<'_>, details: bool) -> object::Result<Value> {
    let mut libraries = BTreeSet::new();
    let mut imports = BTreeSet::new();
    for item in file.imports()? {
        let item = item?;
        // Mach-O install names can be absolute. Only publish the leaf.
        let library = String::from_utf8_lossy(item.library());
        let leaf = library.rsplit(['/', '\\']).next().unwrap_or("");
        if !leaf.is_empty() {
            libraries.insert(leaf.to_owned());
        }
        if !details { continue; }
        let symbol = match item.name() {
            NameOrOrdinal::Name(bytes) => String::from_utf8_lossy(bytes).into_owned(),
            NameOrOrdinal::Ordinal(number) => format!("#{number}"),
        };
        imports.insert((leaf.to_owned(), symbol));
    }
    let mut result = json!({"libraries": libraries});
    if details { result["symbols"] = json!(imports); }
    Ok(result)
}

// Group related platform bridge entries under the capability they implement.
// This is evidence about the PE input sections, not a Wang function inventory.
fn pe_domain(entry: &str) -> Option<&'static str> {
    Some(match entry {
        "wang_win_read_buffer" | "wang_win_fs" => "fs",
        "wang_win_recv_into" | "wang_win_net" => "net",
        "wang_win_server" => "server",
        "wang_win_os" => "os",
        "wang_win_exec" => "exec",
        "wang_win_sync" | "wang_win_atomic" => "sync",
        "wang_frame_codec" => "frame_codec",
        "wang_sys_dispatch" => "mixed",
        _ => return None,
    })
}

fn pe_domains(entries: &BTreeSet<String>) -> BTreeSet<&'static str> {
    entries.iter().filter_map(|s| pe_domain(s)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_atomic_is_reported_only_as_a_live_sync_provider() {
        assert!(pe_domains(&BTreeSet::from(["wang_win_atomic_unverified".into()])).is_empty());
        let mut entries = BTreeSet::from(["wang_win_atomic".into()]);
        assert_eq!(pe_domains(&entries), BTreeSet::from(["sync"]));
        entries.insert("wang_win_sync".into());
        entries.insert("wang_win_os".into());
        assert_eq!(pe_domains(&entries), BTreeSet::from(["os", "sync"]));
    }
}

pub(super) fn describe(build: &Build, product: &NativeBuild, plugins: bool) -> Result<Value, String> {
    describe_inner(build, product, plugins, false)
}

/// Explicit ordinary generation publication self-links without a plugin tail.
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(super) fn describe_published_generation(build: &Build, product: &NativeBuild) -> Result<Value, String> {
    describe_inner(build, product, false, true)
}

fn describe_inner(
    build: &Build, product: &NativeBuild, plugins: bool, artifact_sha256: bool,
) -> Result<Value, String> {
    let obj_bytes = fs::read(&product.object).map_err(|e| format!("cannot read native object: {e}"))?;
    let obj = File::parse(obj_bytes.as_slice()).map_err(|e| format!("invalid native object: {e}"))?;
    let details = std::env::var("WANG_RETENTION_DETAILS").as_deref() == Ok("1");

    let exe = fs::File::open(&product.executable).map_err(|e| format!("cannot read native image: {e}"))?;
    let size = exe.metadata().map_err(|e| e.to_string())?.len();
    let appended = size.checked_sub(product.linked_bytes).ok_or("native image shrank after link")?;
    if artifact_sha256 && appended != 0 {
        // The staged no-plugin builder does not append anything. Never
        // describe a linked prefix as the digest of the complete executable.
        return Err("published native image differs in size from the complete self-linked image".into());
    }
    // Do not read or try to parse an appended plugin host as part of the image.
    let mut bytes = Vec::new();
    exe.take(product.linked_bytes).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 != product.linked_bytes {
        return Err("native image changed while collecting retention evidence".into());
    }
    let image = File::parse(bytes.as_slice()).map_err(|e| format!("invalid native image: {e}"))?;
    let imports = image_imports(&image, details).unwrap_or_else(|err| json!({"error": err.to_string()}));

    let mut modules: Vec<_> = build.program.modules.iter().collect();
    modules.sort_by_key(|m| m.id);
    let modules: Vec<_> = modules.into_iter().map(|m| {
        let imports: BTreeSet<_> = m.aliases.values().copied().collect();
        json!({
            "id": m.id,
            "file": basename(&m.source.path),
            "imports": imports,
            "packages": m.package_imports,
            "excluded": product.excluded_modules.contains_key(&m.id),
            "excluded_by": product.excluded_modules.get(&m.id),
            "state": if product.excluded_modules.contains_key(&m.id) { "excluded" } else { "included" },
        })
    }).collect();
    let pe_runtime = product.pe_runtime.as_ref().map(|stats| json!({
        "kept_chunks": stats.kept_chunks,
        "omitted_chunks": stats.omitted_chunks,
        "kept_raw_bytes": stats.kept_raw_bytes,
        "omitted_raw_bytes": stats.omitted_raw_bytes,
        "domains": pe_domains(&stats.kept_entries),
    }));
    let mut report = json!({
        "format": "wang-retention/1",
        "granularity": "module",
        "pe_runtime": pe_runtime,
        "reflection": {
            "folded_calls": product.metadata.folded_calls,
            "dynamic_calls": product.metadata.dynamic_calls,
            "rows": product.metadata.rows,
            "table_bytes": product.metadata.table_bytes,
        },
        "triple": product.target,
        "plugins": plugins,
        "requested_pruning": product.requested_pruning,
        "modules": modules,
        "object": {
            "file": basename(&product.object),
            "format": format!("{:?}", obj.format()),
            "bytes": obj_bytes.len(),
            "sections": sections(&obj),
        },
        "image": {
            "file": basename(&product.executable),
            "format": format!("{:?}", image.format()),
            "bytes": size,
            "linked_bytes": product.linked_bytes,
            "appended_bytes": appended,
            "sections": sections(&image),
            "imports": imports,
            "has_symbol_table": image.symbol_table().is_some(),
        },
    });
    if artifact_sha256 {
        use sha2::{Digest, Sha256};
        report["image"]["sha256"] = json!(format!("{:x}", Sha256::digest(&bytes)));
        report["object"]["sha256"] = json!(format!("{:x}", Sha256::digest(&obj_bytes)));
    }
    if !details { return Ok(report); }

    // Opt-in only: no symbol walk, relocation scan or per-function JSON on
    // the regular path. The compiler and linker have already finished.
    let (declared, referenced) = externals(&obj)
        .map_err(|e| format!("cannot inspect native relocations: {e}"))?;
    let object_defs = definitions(&obj);
    let visible_defs = definitions(&image);
    let mut globals: Vec<_> = build.program.globals.values().collect();
    globals.sort_by(|a, b| a.key.cmp(&b.key));
    let globals: Vec<_> = globals.into_iter().map(|g| json!({
        "key": g.key,
        "module": g.module,
        "initialized": g.init.is_some(),
        "emitted": !product.excluded_modules.contains_key(&g.module),
    })).collect();

    let mut functions: Vec<_> = build.program.functions.values().collect();
    functions.sort_by(|a, b| a.key.cmp(&b.key));
    let functions: Vec<_> = functions.into_iter().map(|f| {
        let (reason, parent) = match product.retained_by.get(&f.key) {
            Some(RetainedBy::Entry) => ("entry", None),
            Some(RetainedBy::Initializer(key)) => ("initializer", Some(key)),
            Some(RetainedBy::Caller(key)) => ("caller", Some(key)),
            None if product.excluded_modules.contains_key(&f.module) => ("excluded", None),
            None => ("unreachable", None),
        };
        let symbol = product.function_symbol(&f.key);
        json!({
            "key": f.key, "module": f.module, "symbol": symbol,
            "reason": reason, "parent": parent,
            "object_defined": object_defs.contains(&symbol),
            "image_visible": visible_defs.contains(&symbol),
        })
    }).collect();
    report["functions"] = Value::Array(functions);
    report["globals"] = Value::Array(globals);
    report["retained_count"] = json!(product.retained_by.len());
    report["reflection"]["targets"] = json!(product.metadata.targets);
    report["object"]["undefined"] = json!(declared);
    report["object"]["referenced"] = json!(referenced);
    report["image"]["visible_wang_definitions"] = json!(visible_defs);
    if let Some(stats) = &product.pe_runtime {
        report["pe_runtime"]["kept_entries"] = json!(stats.kept_entries);
    }
    Ok(report)
}
