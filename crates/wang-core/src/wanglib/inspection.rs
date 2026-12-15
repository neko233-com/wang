//! Read-only evidence about a bounded ordinary transport, not an install
//! operation, a durable symbol identity, or authority over a consumer.
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use serde::{de::IgnoredAny, Serialize};
use sha2::{Digest, Sha256};

use super::{check_decoded_header, read_header, ArchiveConsumer, ArchiveTarget, LibLink, ABI_VERSION, MAGIC};
use crate::driver::snapshot_path;
use crate::manifest::ModulePolicy;
use crate::types::Type;

const MAX_BYTES: u64 = 1024 * 1024;
const MAX_SOURCES: usize = 128;
const MAX_EDGES: usize = 512;
const MAX_SIGNATURES: usize = 2048;

#[derive(Serialize)]
pub struct Interface {
    scope: &'static str,
    package: String,
    package_version: Option<String>,
    abi: u32,
    target: String,
    entry: String,
    files: Vec<Source>,
    relative_imports: Vec<RelativeEdge>,
    package_links: Vec<LibLink>,
    signatures: Vec<Signature>,
    omitted_public_functions: usize,
    declared_required: Vec<String>,
    checked_referenced: BTreeSet<String>,
    baked_policy: ModulePolicy,
}

#[derive(Serialize)]
struct Source {
    file: String,
    bytes: usize,
    sha256: String,
}

#[derive(Serialize, Ord, PartialOrd, Eq, PartialEq)]
struct RelativeEdge {
    from: String,
    alias: String,
    to: String,
}

#[derive(Serialize)]
struct Signature {
    file: String,
    name: String,
    parameters: Vec<String>,
    result: String,
}

fn scalar(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_))
}

fn insufficient_graph() -> String {
    "E_ARCHIVE_INTERFACE_CLOSURE: cannot prove a complete self-contained checked source graph".into()
}

/// Open one explicitly selected bounded regular archive for inspection.
/// Reuse ordinary package rechecking, but do not return a runnable package.
#[doc(hidden)]
pub fn inspect(file: &Path) -> Result<Interface, String> {
    let io_error = |error| format!("cannot read .wanglib for inspection: {error}");
    let meta = fs::symlink_metadata(file).map_err(io_error)?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Err("archive-interface expects a regular .wanglib file of at most 1 MiB".into());
    }
    let mut stream = File::open(file).map_err(io_error)?.take(MAX_BYTES + 1);
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).map_err(io_error)?;
    if bytes.len() as u64 > MAX_BYTES || bytes.len() as u64 != meta.len() {
        return Err("archive-interface input exceeded its limit or changed size".into());
    }
    inspect_bytes(&bytes)
}

fn inspect_bytes(bytes: &[u8]) -> Result<Interface, String> {
    let header = read_header(bytes)?;
    // Do not silently accept provenance or interpret new top-level metadata.
    // read_header remains the ordinary format/duplicate-known-field decoder.
    let fields: BTreeMap<String, IgnoredAny> = serde_json::from_slice(&bytes[MAGIC.len()..])
        .map_err(|e| format!("cannot inspect archive field names: {e}"))?;
    const ORDINARY_FIELDS: &[&str] = &[
        "format", "abi", "name", "version", "package_version", "entry", "target",
        "files", "links", "required", "policy",
    ];
    if header.abi != ABI_VERSION || header.target != "server"
        || !ORDINARY_FIELDS.iter().all(|field| fields.contains_key(*field))
        || fields.len() != ORDINARY_FIELDS.len()
    {
        return Err("archive-interface only supports current ordinary server ABI2 archives".into());
    }
    if header.files.len() > MAX_SOURCES || header.links.len() > MAX_EDGES {
        return Err("archive-interface source or package edge limit exceeded".into());
    }

    let mut supplied = BTreeMap::new();
    for file in &header.files {
        if !snapshot_path(&file.name) || supplied.insert(file.name.as_str(), file.source.as_str()).is_some() {
            return Err(insufficient_graph());
        }
    }
    if !supplied.contains_key(header.entry.as_str()) {
        return Err(insufficient_graph());
    }
    let mut wire = Vec::new();
    for link in &header.links {
        if !supplied.contains_key(link.from.as_str()) || !supplied.contains_key(link.to.as_str()) {
            return Err(insufficient_graph());
        }
        wire.push((link.from.as_str(), link.package.as_str(), link.to.as_str()));
    }
    wire.sort_unstable();

    let package = check_decoded_header(header.clone(), ArchiveConsumer::Exact(ArchiveTarget::Server))?;
    let program = &package.program;
    let entry = program.modules.get(program.entry).ok_or_else(insufficient_graph)?;
    if entry.path != header.entry || program.modules.len() != supplied.len() {
        return Err(insufficient_graph());
    }

    let mut checked_files = supplied.clone();
    let mut checked_links = Vec::new();
    let mut relative_imports = Vec::new();
    for module in &program.modules {
        if checked_files.remove(module.path.as_str()) != Some(module.source.text.as_str())
            || module.ambiguous_link_target
            || module.aliases.len() != module.source_file_aliases.len() + module.package_imports.len()
        {
            return Err(insufficient_graph());
        }
        for (name, target) in &module.package_imports {
            let module_target = program.modules.get(*target).ok_or_else(insufficient_graph)?;
            if checked_links.len() + relative_imports.len() >= MAX_EDGES {
                return Err("archive-interface source edge limit exceeded".into());
            }
            checked_links.push((module.path.as_str(), name.as_str(), module_target.path.as_str()));
        }
        for alias in &module.source_file_aliases {
            let target = module.aliases.get(alias).and_then(|id| program.modules.get(*id))
                .ok_or_else(insufficient_graph)?;
            if relative_imports.len() + checked_links.len() >= MAX_EDGES {
                return Err("archive-interface source edge limit exceeded".into());
            }
            relative_imports.push(RelativeEdge {
                from: module.path.clone(), alias: alias.clone(), to: target.path.clone(),
            });
        }
    }
    checked_links.sort_unstable();
    if !checked_files.is_empty() || checked_links != wire {
        return Err(insufficient_graph());
    }
    relative_imports.sort_unstable();

    let mut signatures = Vec::new();
    let mut omitted = 0;
    for f in program.functions.values() {
        if !f.is_pub || f.generic_instance.is_some() || f.key != format!("m{}::{}", f.module, f.name) {
            continue;
        }
        if f.is_extern || f.dll.is_some() || f.is_async || f.body.is_none() || !f.type_params.is_empty()
            || f.is_specialization_template() || !f.take_params.is_empty() || !f.mutable_params.is_empty()
            || !f.params.iter().all(|(_, ty)| scalar(ty)) || !(scalar(&f.ret) || f.ret == Type::Void)
        {
            omitted += 1;
            continue;
        }
        let owner = program.modules.get(f.module).ok_or_else(insufficient_graph)?;
        if signatures.len() == MAX_SIGNATURES {
            return Err("archive-interface signature limit exceeded".into());
        }
        signatures.push(Signature {
            file: owner.path.clone(),
            name: f.name.clone(),
            parameters: f.params.iter().map(|(_, ty)| ty.key()).collect(),
            result: f.ret.key(),
        });
    }
    signatures.sort_unstable_by(|a, b| (&a.file, &a.name).cmp(&(&b.file, &b.name)));
    let files = supplied.iter().map(|(&file, source)| Source {
        file: file.to_owned(), bytes: source.len(), sha256: format!("{:x}", Sha256::digest(source.as_bytes())),
    }).collect();
    let package_links = checked_links.into_iter().map(|(from, package, to)| LibLink {
        from: from.into(), package: package.into(), to: to.into(),
    }).collect();
    Ok(Interface {
        scope: "checked-ordinary-archive-local-scalars",
        package: header.name,
        package_version: header.package_version,
        abi: header.abi,
        target: header.target,
        entry: header.entry,
        files,
        relative_imports,
        package_links,
        signatures,
        omitted_public_functions: omitted,
        declared_required: header.required,
        checked_referenced: program.referenced_capabilities().map(str::to_owned).collect(),
        baked_policy: header.policy,
    })
}
