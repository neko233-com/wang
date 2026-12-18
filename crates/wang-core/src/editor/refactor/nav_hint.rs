//! Advisory, bounded declaration navigation. No filesystem, cache root, or
//! authority over usages, rename plans, or edits originates in this format.

use std::{collections::BTreeSet, path::Path};

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{check, decl_span, ensure_current, open_snapshot, path_label, token_suffix, Refusal, Snapshot, BOUNDS, CHECK, INPUT};
use crate::{
    ast::Item,
    checker::CheckedProject,
    manifest::{portable_release::offline_input::{with_navigation_leaf, with_navigation_package, with_navigation_packet}, Manifest},
    parser,
    source::{has_errors, SourceFile, Span},
};

const MAGIC: &[u8; 8] = b"WANGNV01";
const MAX_WIRE: usize = 256 * 1024;
const MAX_FILES: usize = 64;
const MAX_ROWS: usize = 2048;
const MAX_HITS: usize = 32;
const MAX_SOURCE: u32 = 1024 * 1024;
const MAX_PATH: usize = 240;
const MAX_NAME: usize = 128;

// Equality of raw configuration is a usability filter, not a local identity,
// a current-source observation, or authentication of the packet or its rows.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Context {
    manifest_sha: [u8; 32],
    lock_sha: Option<[u8; 32]>,
}

struct Index {
    context: Context,
    files: Vec<FileRow>,
}

struct FileRow {
    path: String,
    source_len: u32,
    rows: Vec<Declaration>,
}

struct Declaration {
    name: String,
    start: u32,
    end: u32,
}

#[derive(Serialize)]
pub struct NavigationCandidate {
    path: String,
    start: u32,
    end: u32,
}

#[derive(Serialize)]
pub struct NavigationHints {
    candidates: Vec<NavigationCandidate>,
    limit_reached: bool,
}

fn portable(path: &str) -> bool {
    path.len() <= MAX_PATH && path_label(Path::new(path)).as_deref() == Some(path)
        && path.split('/').all(|part| {
            if part.starts_with('.') || !part.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
                return false;
            }
            let stem = part.split('.').next().unwrap_or_default().to_ascii_uppercase();
            !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                && !stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"))
                    .is_some_and(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit())
        })
}

fn ident(name: &str) -> bool {
    (1..=MAX_NAME).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && token_suffix(&SourceFile::new("navigation-token.wang", name), Span::new(0, name.len()), name).is_some()
}

fn ordinary(decl: &crate::ast::FnDecl) -> bool {
    !decl.is_async && decl.type_params.is_empty() && decl.annotations.is_empty() && decl.body.is_some()
}

fn from_current(base: &Snapshot, checked: &CheckedProject) -> Option<Index> {
    let context = Context { manifest_sha: base.manifest_sha, lock_sha: base.lock_sha };
    let modules = &base.loaded.modules;
    let mut remaining = MAX_ROWS;
    let mut files = Vec::new();
    for (owner, unit) in modules.iter().enumerate() {
        let path = base.names.get(owner)?.clone();
        if !portable(&path) || unit.id != owner || files.len() >= MAX_FILES { return None; }
        let mut rows = Vec::new();
        for item in &unit.ast.items {
            let Item::Fn(decl) = item else { continue; };
            if !ordinary(decl) || !ident(&decl.name) { continue; }
            let Some(f) = checked.functions.get(&format!("m{owner}::{}", decl.name)) else { continue; };
            if f.module != owner || f.name.as_str() != decl.name.as_str() || f.is_extern || f.is_async || f.generic_instance.is_some() {
                continue;
            }
            remaining = remaining.checked_sub(1)?;
            let span = decl_span(&unit.source, decl)?;
            rows.push(Declaration { name: decl.name.clone(), start: span.start, end: span.end });
        }
        rows.sort_unstable_by_key(|row| row.start);
        files.push(FileRow {
            path, source_len: unit.source.text.len().try_into().ok()?, rows,
        });
    }
    files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    Some(Index { context, files })
}

/// Export from the existing freshly checked, bounded local-package lane.
/// The resulting declaration hints are portable and are not a rename plan.
pub fn export_navigation_index(project: &Path) -> Result<Vec<u8>, Refusal> {
    with_navigation_package(project, |held, manifest, lock| {
        let expected = held_context(held, manifest, lock).ok_or(INPUT)?;
        let (root, base) = open_snapshot(held, None)?;
        if expected != (Context { manifest_sha: base.manifest_sha, lock_sha: base.lock_sha }) {
            return Err(INPUT);
        }
        let checked = check(base.loaded.modules.clone(), &base.loaded).map_err(|_| CHECK)?;
        let index = from_current(&base, &checked).ok_or(BOUNDS)?;
        let packet = index.encode().ok_or(BOUNDS)?;
        ensure_current(held, &root, &base)?;
        Ok(packet)
    }).map_err(|_| INPUT)?
}

fn held_context(root: &Path, manifest: &[u8], lock: Option<&[u8]>) -> Option<Context> {
    let text = std::str::from_utf8(manifest).ok()?;
    let parsed = Manifest::parse(&root.join("wang.toml"), text).ok()?;
    if path_label(Path::new(&parsed.package.entry)).as_deref() != Some(parsed.package.entry.as_str()) {
        return None;
    }
    let manifest_sha = Sha256::digest(manifest).into();
    let lock_sha = match lock {
        Some(raw) => {
            std::str::from_utf8(raw).ok()?;
            Some(Sha256::digest(raw).into())
        }
        None => None,
    };
    Some(Context { manifest_sha, lock_sha })
}

/// The named package's two fixed configuration inputs and the explicitly
/// selected index are the only file reads. No .wang/row path, imports or Git.
pub fn navigation_hints(project: &Path, packet: &Path, name: &str) -> Option<NavigationHints> {
    if !ident(name) { return None; }
    with_navigation_package(project, |held, manifest, lock| {
        let pins = held_context(held, manifest, lock)?;
        let result = with_navigation_packet(packet, |raw| Index::decode(raw, pins)?.hints(name)).ok()??;
        (!result.candidates.is_empty()).then_some(result)
    }).ok()?
}

/// Prove only one caller-nominated declaration token in the selected held
/// file's current bytes. This is not a resolved symbol or a graph check.
pub fn navigation_site(
    project: &Path, file: &str, start: u32, end: u32, name: &str,
) -> Option<NavigationCandidate> {
    if !portable(file) || !ident(name) || end > MAX_SOURCE
        || end.checked_sub(start)? != name.len() as u32
    {
        return None;
    }
    with_navigation_leaf(project, file, |root, config, lock, raw| {
        held_context(root, config, lock)?;
        let text = std::str::from_utf8(raw).ok()?;
        let source = SourceFile::new("navigation-leaf.wang", text);
        let (ast, diagnostics) = parser::parse_file(source.clone());
        if has_errors(&diagnostics) { return None; }
        let mut named = ast.items.iter().filter_map(|item| match item {
            Item::Fn(decl) if decl.name.as_str() == name => Some(decl),
            _ => None,
        });
        let decl = named.next()?;
        if named.next().is_some() || !ordinary(decl) { return None; }
        let span = decl_span(&source, decl)?;
        if span.start != start || span.end != end
            || text.get(start as usize..end as usize) != Some(name)
        {
            return None;
        }
        Some(NavigationCandidate { path: file.to_owned(), start, end })
    }).ok()?
}

fn at(out: &mut Vec<u8>, bytes: &[u8]) -> Option<()> {
    if out.len().checked_add(bytes.len())? > MAX_WIRE { return None; }
    out.extend_from_slice(bytes);
    Some(())
}

fn text(out: &mut Vec<u8>, value: &str) -> Option<()> {
    at(out, &u16::try_from(value.len()).ok()?.to_le_bytes())?;
    at(out, value.as_bytes())
}

fn write_context(out: &mut Vec<u8>, context: Context) -> Option<()> {
    at(out, &context.manifest_sha)?;
    at(out, &[u8::from(context.lock_sha.is_some())])?;
    if let Some(lock) = context.lock_sha { at(out, &lock)?; }
    Some(())
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, size: usize) -> Option<&'a [u8]> {
        let head = self.0.get(..size)?;
        self.0 = self.0.get(size..)?;
        Some(head)
    }
    fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> { self.take(N)?.try_into().ok() }
    fn u16(&mut self) -> Option<usize> { Some(usize::from(u16::from_le_bytes(self.bytes()?))) }
    fn u32(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.bytes()?)) }
    fn text(&mut self, cap: usize) -> Option<String> {
        let len = self.u16()?;
        if !(1..=cap).contains(&len) { return None; }
        Some(std::str::from_utf8(self.take(len)?).ok()?.to_owned())
    }
    fn context(&mut self) -> Option<Context> {
        let manifest_sha = self.bytes()?;
        let lock_sha = match self.bytes::<1>()?[0] {
            0 => None,
            1 => Some(self.bytes()?),
            _ => return None,
        };
        Some(Context { manifest_sha, lock_sha })
    }
}

impl Index {
    fn encode(&self) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        at(&mut out, MAGIC)?;
        write_context(&mut out, self.context)?;
        at(&mut out, &u16::try_from(self.files.len()).ok()?.to_le_bytes())?;
        for file in &self.files {
            text(&mut out, &file.path)?;
            at(&mut out, &file.source_len.to_le_bytes())?;
            at(&mut out, &u16::try_from(file.rows.len()).ok()?.to_le_bytes())?;
            for row in &file.rows {
                text(&mut out, &row.name)?;
                at(&mut out, &row.start.to_le_bytes())?;
                at(&mut out, &row.end.to_le_bytes())?;
            }
        }
        let checksum: [u8; 32] = Sha256::digest(&out).into();
        at(&mut out, &checksum)?;
        // One shared grammar/canonicality decision on both paths. No cache
        // row is published which this independently pinned reader would refuse.
        Self::decode(&out, self.context)?;
        Some(out)
    }

    fn decode(raw: &[u8], expected: Context) -> Option<Self> {
        if raw.len() > MAX_WIRE { return None; }
        let body_len = raw.len().checked_sub(32)?;
        let (body, checksum) = raw.split_at(body_len);
        let computed: [u8; 32] = Sha256::digest(body).into();
        if computed.as_slice() != checksum { return None; }
        let mut input = Reader(body);
        if input.take(MAGIC.len())? != MAGIC.as_slice() || input.context()? != expected { return None; }
        let count = input.u16()?;
        if !(1..=MAX_FILES).contains(&count) { return None; }
        let mut files: Vec<FileRow> = Vec::with_capacity(count);
        let mut seen = BTreeSet::new();
        let mut remaining = MAX_ROWS;
        for _ in 0..count {
            let path = input.text(MAX_PATH)?;
            if !portable(&path) || files.last().is_some_and(|last| last.path.as_str() >= path.as_str())
                || !seen.insert(path.to_ascii_lowercase())
            { return None; }
            let source_len = input.u32()?;
            if source_len > MAX_SOURCE { return None; }
            let n = input.u16()?;
            remaining = remaining.checked_sub(n)?;
            let mut rows = Vec::with_capacity(n);
            let mut previous = 0;
            for _ in 0..n {
                let name = input.text(MAX_NAME)?;
                let start = input.u32()?;
                let end = input.u32()?;
                if !ident(&name) || start < previous || end > source_len
                    || end.checked_sub(start)? != name.len() as u32
                { return None; }
                rows.push(Declaration { name, start, end });
                previous = end;
            }
            {
                let mut names = BTreeSet::new();
                if rows.iter().any(|row| !names.insert(row.name.as_str())) { return None; }
            }
            files.push(FileRow { path, source_len, rows });
        }
        if !input.0.is_empty() { return None; }
        Some(Self { context: expected, files })
    }

    fn hints(&self, name: &str) -> Option<NavigationHints> {
        if !ident(name) { return None; }
        let mut candidates = Vec::new();
        for file in &self.files {
            for row in file.rows.iter().filter(|row| row.name == name) {
                if candidates.len() == MAX_HITS {
                    return Some(NavigationHints { candidates, limit_reached: true });
                }
                candidates.push(NavigationCandidate { path: file.path.clone(), start: row.start, end: row.end });
            }
        }
        Some(NavigationHints { candidates, limit_reached: false })
    }
}
