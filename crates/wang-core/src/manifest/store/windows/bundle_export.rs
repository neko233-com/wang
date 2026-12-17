//! First source WANGTR01 producer: one local, import-free checked leaf.
//! Retains actual raw members and their native file custody. The result is
//! an in-memory content frame, not a path publisher, origin or use grant.
use super::{checked_file, identify, physical_path, HeldDir, Id};
use crate::{
    ast::Item,
    checker::{self, ModuleUnit},
    loader::{require_plain_program, require_plain_units},
    manifest::{portable_release::{portable_name, stable_exact_version}, Manifest},
    parser,
    project::LocalWorkspaceRoot,
    source::{Diagnostic, SourceFile, Span},
};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

use super::super::{copy_exact, validate_path, ContentId, ModuleTreeEntry, ModuleTreeManifest, BUFFER};

const MAX_MANIFEST: u64 = 64 * 1024;
const MAX_ENTRY: u64 = 1024 * 1024;
const MAX_ROOT_CHAIN: usize = 33;
const CODE: &str = "E_STORE_BUNDLE_SOURCE";
type Failure = Vec<Diagnostic>;

fn refused(detail: &'static str) -> Failure {
    vec![Diagnostic::error_code(None, Span::default(), CODE, detail)]
}

struct Member {
    path: PathBuf,
    name: String,
    file: File,
    id: Id,
    bytes: Vec<u8>,
    row: ModuleTreeEntry,
}

impl Member {
    fn read(parent: &HeldDir, name: String, cap: u64) -> Result<Self, Failure> {
        let deny = || refused("cannot hold the exact bounded module file");
        validate_path(&name, 0).map_err(|_| deny())?;
        let leaf = name.rsplit('/').next().ok_or_else(deny)?;
        let path = parent.path.join(leaf);
        // Same one-link ordinary path, pre-open NO_RECALL and no other
        // write/delete sharing as the existing store's physical read lane.
        let (mut file, id) = checked_file(&path, parent.id.volume).map_err(|_| deny())?;
        let expected = file.metadata().map_err(|_| deny())?.len();
        validate_path(&name, expected).map_err(|_| deny())?;
        if expected > cap || id == parent.id { return Err(deny()); }
        let mut bytes = Vec::new();
        (&mut file).take(expected + 1).read_to_end(&mut bytes).map_err(|_| deny())?;
        if bytes.len() as u64 != expected { return Err(deny()); }
        use sha2::{Digest, Sha256};
        let row = ModuleTreeEntry { path: name.clone(), len: expected, sha256: Sha256::digest(&bytes).into() };
        let member = Self { path, name, file, id, bytes, row };
        member.check(parent)?;
        Ok(member)
    }

    fn check(&self, parent: &HeldDir) -> Result<(), Failure> {
        let deny = || refused("module source identity changed while preparing bundle");
        let leaf = self.name.rsplit('/').next().ok_or_else(deny)?;
        let directory = physical_path(&parent.file).map_err(|_| deny())?;
        if self.path != parent.path.join(leaf)
            || identify(&self.file, false).map_err(|_| deny())? != self.id
            || physical_path(&self.file).map_err(|_| deny())? != directory.join(leaf)
            || self.file.metadata().map_err(|_| deny())?.len() != self.row.len
        { return Err(deny()); }
        Ok(())
    }
}

fn nested_owner_absent(parent: &HeldDir) -> Result<(), Failure> {
    for marker in ["wang.toml", "wang.project.toml"] {
        // Metadata only. A symlink, inaccessible entry or any nested
        // declaration is a refusal, never another owner or file to read.
        if !fs::symlink_metadata(parent.path.join(marker))
            .is_err_and(|err| err.kind() == std::io::ErrorKind::NotFound)
        {
            return Err(refused("entry crosses a nested module or workspace boundary"));
        }
    }
    Ok(())
}

fn direct_dir(parent: &HeldDir, path: &Path) -> Result<HeldDir, Failure> {
    let deny = || refused("module ancestry is not one ordinary fixed-volume path");
    let name = path.file_name().ok_or_else(deny)?;
    if path.parent() != Some(parent.path.as_path()) { return Err(deny()); }
    let candidate = HeldDir::open(path.to_owned()).map_err(|_| deny())?;
    if candidate.id.volume != parent.id.volume || candidate.id == parent.id
        || physical_path(&candidate.file).map_err(|_| deny())?
            != physical_path(&parent.file).map_err(|_| deny())?.join(name)
    { return Err(deny()); }
    Ok(candidate)
}

fn hold_module_root(root: &LocalWorkspaceRoot) -> Result<Vec<HeldDir>, Failure> {
    let deny = || refused("expected the exact admitted local module directory");
    super::local_syntax(root.path()).map_err(|_| deny())?;
    let mut chain: Vec<_> = root.path().ancestors().filter(|dir| dir.is_absolute())
        .take(MAX_ROOT_CHAIN + 1).collect();
    if chain.len() < 2 || chain.len() > MAX_ROOT_CHAIN { return Err(deny()); }
    chain.reverse();
    let head = HeldDir::open(chain[0].to_owned()).map_err(|_| deny())?;
    super::fixed_ntfs(&head.file).map_err(|_| deny())?;
    // A substituted or nested volume path is not the direct volume root.
    if physical_path(&head.file).map_err(|_| deny())?.components().count() != 2 {
        return Err(deny());
    }
    let mut held = vec![head];
    for path in &chain[1..] {
        let next = direct_dir(held.last().ok_or_else(deny)?, path)?;
        held.push(next);
    }
    Ok(held)
}

fn parse_direct_package(manifest: &Member) -> Result<Manifest, Failure> {
    let deny = || refused("bundle requires one explicit source-only leaf manifest");
    let raw = std::str::from_utf8(&manifest.bytes).map_err(|_| deny())?;
    let schema: toml::Value = toml::from_str(raw).map_err(|_| deny())?;
    let table = schema.as_table().ok_or_else(deny)?;
    if table.len() != 1 { return Err(deny()); }
    let package = table.get("package").and_then(toml::Value::as_table).ok_or_else(deny)?;
    if !["name", "version", "entry"].into_iter().all(|key| package.get(key).and_then(toml::Value::as_str).is_some())
        || package.keys().any(|key| !matches!(key.as_str(), "name" | "version" | "entry" | "description" | "authors"))
    { return Err(deny()); }
    let parsed = Manifest::parse(&manifest.path, raw).map_err(|_| deny())?;
    if !portable_name(&parsed.package.name, true) || !stable_exact_version(&parsed.package.version)
        || !parsed.package.entry.ends_with(".wang")
        || parsed.build.is_some() || !parsed.dependencies.is_empty()
        || !parsed.modules.is_default() || parsed.package.stable_id.is_some()
    { return Err(deny()); }
    validate_path(&parsed.package.entry, 0).map_err(|_| deny())?;
    Ok(parsed)
}

fn check_exact_leaf(root: &HeldDir, member: &Member) -> Result<(), Failure> {
    let text = std::str::from_utf8(&member.bytes)
        .map_err(|_| refused("module entry is not UTF-8"))?;
    let source = SourceFile::new(member.path.clone(), text);
    let (ast, diagnostics) = parser::parse_file(source.clone());
    if crate::source::has_errors(&diagnostics) { return Err(diagnostics); }
    if ast.items.iter().any(|item| matches!(item, Item::Import(_)))
        || !ast.items.iter().any(|item| matches!(item, Item::Fn(f) if f.is_pub))
    {
        return Err(refused("first bundle requires a public source leaf without imports"));
    }
    let module = ModuleUnit {
        id: 0, path: member.path.display().to_string(), source, ast,
        aliases: Default::default(), source_file_aliases: Default::default(),
        package_root: root.path.clone(), is_dep: true,
    };
    require_plain_units(std::slice::from_ref(&module))?;
    // Invoke the actual ordinary Wang checker once, on the same bytes
    // retained for packing. No project discovery, loader or executor.
    let no_capabilities = BTreeSet::new();
    let checked = checker::check(vec![module], 0, Some(&no_capabilities))?;
    require_plain_program(&checked)?;
    use crate::types::Type;
    let scalar = |ty: &Type| matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_));
    if checked.functions.values().any(|function|
        !function.params.iter().all(|(_, ty)| scalar(ty))
        || !(scalar(&function.ret) || function.ret == Type::Void))
    {
        return Err(refused("first bundle requires ordinary scalar function signatures"));
    }
    Ok(())
}

/// A complete WANGTR01 frame known to come from the original two held
/// files. It owns bytes, not a disk destination, trusted origin or lock.
pub(crate) struct SourceBundleFrame {
    id: ContentId,
    bytes: Vec<u8>,
}

impl SourceBundleFrame {
    pub(crate) fn content_id(&self) -> ContentId { self.id }
    pub(crate) fn bytes(&self) -> &[u8] { &self.bytes }

    pub(crate) fn from_local_leaf(owner: &LocalWorkspaceRoot) -> Result<Self, Failure> {
        let held = hold_module_root(owner)?;
        let root = held.last().ok_or_else(|| refused("missing exact module root"))?;
        let index = Member::read(root, "wang.toml".into(), MAX_MANIFEST)?;
        let manifest = parse_direct_package(&index)?;
        let entry_name = manifest.package.entry;
        let mut descendants = Vec::new();
        let (prefix, _) = entry_name.rsplit_once('/').unwrap_or(("", entry_name.as_str()));
        for part in prefix.split('/').filter(|part| !part.is_empty()) {
            let parent = descendants.last().unwrap_or(root);
            let sub = direct_dir(parent, &parent.path.join(part))?;
            nested_owner_absent(&sub)?;
            descendants.push(sub);
        }
        let parent = descendants.last().unwrap_or(root);
        let member = Member::read(parent, entry_name, MAX_ENTRY)?;
        if member.id == index.id { return Err(refused("module entry aliases its manifest")); }
        check_exact_leaf(root, &member)?;

        let recheck = || {
            for directory in held.iter().chain(&descendants) {
                directory.check().map_err(|_| refused("module ancestry changed during export"))?;
            }
            for sub in &descendants { nested_owner_absent(sub)?; }
            index.check(root)?;
            member.check(parent)
        };
        recheck()?;
        let mut ordered = [&index, &member];
        ordered.sort_by(|a, b| a.name.cmp(&b.name));
        let header = ModuleTreeManifest::from_ordered(ordered.iter().map(|item| item.row.clone()).collect())
            .map_err(|_| refused("cannot encode the exact canonical module tree"))?;
        let size = header.canonical_bytes().len() + header.payload_len() as usize;
        let mut bytes = Vec::with_capacity(size);
        bytes.extend_from_slice(header.canonical_bytes());
        let mut buffer = [0; BUFFER];
        for item in ordered {
            let mut raw = item.bytes.as_slice();
            copy_exact(&mut raw, &mut bytes, item.row.len, &item.row.sha256, &mut buffer)
                .map_err(|_| refused("module content changed while framing"))?;
            if !raw.is_empty() { return Err(refused("module member has trailing bytes")); }
        }
        if bytes.len() != size { return Err(refused("module frame length disagrees")); }
        recheck()?;
        Ok(Self { id: header.content_id(), bytes })
    }
}
