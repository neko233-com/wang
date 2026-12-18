//! Read-only semantic rename for one checked, explicitly local Wang package.

use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}, sync::Arc};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    ast::{ExprId, ExprKind, FnDecl, Item},
    checker::{self, CheckedProject, ModuleUnit, Res},
    edit_plan::{plan_file, PlannedFile, RawEdit},
    lexer::{self, StrPart, TokenKind},
    loader::{self, LoadedProject},
    manifest::{Manifest, Project},
    parser,
    project::LocalWorkspaceRoot,
    source::{has_errors, SourceFile, Span},
    Type,
};

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
mod nav_hint;
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub use nav_hint::{export_navigation_index, navigation_hints, navigation_site, NavigationCandidate, NavigationHints};
mod patch;

const MAX_EDITS: usize = 2048;
const MAX_NAME_BYTES: usize = 128;
pub const FORMAT: &str = "wang-refactor-rename/1";
pub const USAGES_FORMAT: &str = "wang-refactor-usages/1";
const LOCAL_SCOPE: &str = "checked-local-file-import-graph";

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Refusal {
    pub code: &'static str,
    pub message: &'static str,
}

const INPUT: Refusal = Refusal { code: "E_REFACTOR_INPUT", message: "expected an explicit local package and an exact portable relative .wang path" };
const GRAPH: Refusal = Refusal { code: "E_REFACTOR_GRAPH", message: "unsupported or invalid local source graph; only bounded in-package file imports are admitted" };
const CHECK: Refusal = Refusal { code: "E_REFACTOR_CHECK", message: "the original source graph does not pass Wang checking" };
const SITE: Refusal = Refusal { code: "E_REFACTOR_SITE", message: "no uniquely resolved ordinary free-function name at this UTF-8 byte offset" };
const SCOPE: Refusal = Refusal { code: "E_REFACTOR_SCOPE", message: "this symbol has an unsupported declaration or a use outside the admitted direct-call rename lane" };
const NAME: Refusal = Refusal { code: "E_REFACTOR_NAME", message: "replacement is identical, invalid, reserved, or appears as an identifier in the checked graph" };
const BOUNDS: Refusal = Refusal { code: "E_REFACTOR_LIMIT", message: "edit count, byte budget, or exact-token validation refused the plan" };
const PATCH: Refusal = Refusal { code: "E_REFACTOR_OVERLAY", message: "edited in-memory graph does not preserve the exact checked call sites" };
const PLAN_MISMATCH: Refusal = Refusal { code: "E_REFACTOR_PLAN_MISMATCH", message: "expected rename plan is malformed or does not match the exact checked target and edits" };
const SYMBOL_MISMATCH: Refusal = Refusal { code: "E_REFACTOR_SYMBOL_MISMATCH", message: "expected symbol is malformed or does not match the checked selection" };
const STALE: Refusal = Refusal { code: "E_REFACTOR_STALE", message: "the expected snapshot is stale or checked inputs changed before the plan was emitted" };

#[derive(Debug, Serialize)]
pub struct SnapshotInput {
    pub path: String,
    pub sha256: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RenamePlan {
    pub scope: &'static str,
    pub snapshot_sha256: String,
    pub snapshot_symbol_id: String,
    pub plan_sha256: String,
    pub inputs: Vec<SnapshotInput>,
    pub declaration_file: String,
    pub declaration_start: usize,
    pub declaration_end: usize,
    pub old: String,
    pub replacement: String,
    pub files: Vec<PlannedFile>,
}

#[derive(Debug, Serialize)]
pub struct SymbolSite {
    pub path: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Serialize)]
pub struct UsageReport {
    pub scope: &'static str,
    pub snapshot_sha256: String,
    pub snapshot_symbol_id: String,
    pub inputs: Vec<SnapshotInput>,
    pub name: String,
    pub declaration: SymbolSite,
    pub usages: Vec<SymbolSite>,
}

struct Snapshot {
    loaded: LoadedProject,
    manifest_sha: [u8; 32],
    lock_sha: Option<[u8; 32]>,
    names: Vec<String>,
    sha: String,
}

fn path_label(path: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for component in path.components() {
        let std::path::Component::Normal(part) = component else { return None; };
        let part = part.to_str()?;
        if part.is_empty() || part.starts_with(' ') || part.ends_with(['.', ' '])
            || part.chars().any(|c| c.is_control() || matches!(c, '\\' | ':' | '"' | '<' | '>' | '|' | '?' | '*'))
        {
            return None;
        }
        parts.push(part);
    }
    let label = parts.join("/");
    (!label.is_empty() && label.len() <= 240 && label.ends_with(".wang")).then_some(label)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().join("")
}

fn snapshot(root: &LocalWorkspaceRoot) -> Result<Snapshot, Refusal> {
    let manifest_file = root.admit_file(&root.path().join("wang.toml")).map_err(|_| INPUT)?;
    let raw = loader::read_refactor_text(&manifest_file, loader::REFACTOR_CONFIG_BYTES).map_err(|_| INPUT)?;
    let manifest = Manifest::parse(&manifest_file, &raw).map_err(|_| INPUT)?;
    if path_label(Path::new(&manifest.package.entry)).as_deref() != Some(manifest.package.entry.as_str()) {
        return Err(INPUT);
    }
    let project = Project {
        root: root.path().to_owned(),
        entry: manifest.entry_path(root.path()),
        manifest,
        single_file: false,
    };
    let loaded = loader::load_refactor_snapshot(&project, root).map_err(|_| GRAPH)?;
    let configs = loaded.consumed_configs.as_deref().ok_or(GRAPH)?;
    let [config] = configs else { return Err(GRAPH); };
    if config.root != root.path() || loaded.root != root.path() {
        return Err(GRAPH);
    }
    let lock_sha = config.lock_digest;
    let manifest_sha: [u8; 32] = Sha256::digest(raw.as_bytes()).into();
    let mut names = Vec::with_capacity(loaded.modules.len());
    let mut unique = BTreeSet::new();
    let mut hash = Sha256::new();
    hash.update(b"wang-refactor-local-ordinary/1\0");
    hash.update(manifest_sha);
    hash.update([u8::from(lock_sha.is_some())]);
    if let Some(sha) = lock_sha { hash.update(sha); }
    hash.update((loaded.entry as u64).to_le_bytes());
    hash.update((loaded.modules.len() as u64).to_le_bytes());
    for (slot, module) in loaded.modules.iter().enumerate() {
        let relative = module.source.path.strip_prefix(root.path()).map_err(|_| GRAPH)?;
        let name = path_label(relative).ok_or(GRAPH)?;
        // A case-only Windows alias must not produce two edit groups.
        if module.id != slot || module.package_root != root.path() || !unique.insert(name.to_lowercase())
            || module.aliases.keys().any(|alias| !module.source_file_aliases.contains(alias))
        {
            return Err(GRAPH);
        }
        hash.update((name.len() as u64).to_le_bytes());
        hash.update(name.as_bytes());
        hash.update(Sha256::digest(module.source.text.as_bytes()));
        names.push(name);
    }
    Ok(Snapshot { loaded, manifest_sha, lock_sha, names, sha: hex(&hash.finalize()) })
}

fn check(modules: Vec<ModuleUnit>, loaded: &LoadedProject) -> Result<CheckedProject, ()> {
    let policy = &loaded.manifest.modules;
    let allowed = (!policy.is_default()).then(|| policy.effective_allow(None));
    checker::check(modules, loaded.entry, allowed.as_ref()).map_err(|_| ())
}

fn decl_span(source: &Arc<SourceFile>, decl: &FnDecl) -> Option<Span> {
    // Ordinary declarations have their Fn token first, but a visibility
    // modifier can be included in the stored declaration range.
    let start = decl.span.start as usize;
    let end = decl.span.end as usize;
    // Limit header lexing at most to the bounded name portion. Using the
    // checked declaration's body start avoids lexing bodies for each name.
    let end = decl.body.as_ref().map_or(end, |body| body.span.start as usize);
    let (tokens, diagnostics) = lexer::lex_range(source.clone(), start, end);
    if has_errors(&diagnostics) { return None; }
    let tokens = match tokens.first()?.kind {
        TokenKind::Pub => &tokens[1..],
        _ => tokens.as_slice(),
    };
    let [f, name, ..] = tokens else { return None; };
    (matches!(f.kind, TokenKind::Fn) && matches!(&name.kind, TokenKind::Ident(value) if value == &decl.name))
        .then_some(name.span)
}

fn token_suffix(source: &Arc<SourceFile>, span: Span, name: &str) -> Option<Span> {
    let end = span.end as usize;
    let start = end.checked_sub(name.len())?;
    if start < span.start as usize || source.text.get(start..end) != Some(name) { return None; }
    let (tokens, diagnostics) = lexer::lex_range(source.clone(), start, end);
    if !diagnostics.is_empty() { return None; }
    let [token, eof] = tokens.as_slice() else { return None; };
    (token.span == Span::new(start, end) && matches!(&token.kind, TokenKind::Ident(value) if value == name)
        && matches!(eof.kind, TokenKind::Eof)).then_some(token.span)
}

#[derive(Debug)]
struct CallSite {
    module: usize,
    target: usize,
    name: String,
    token: Span,
}

fn calls(modules: &[ModuleUnit], program: &CheckedProject) -> BTreeMap<ExprId, CallSite> {
    let mut next = 0;
    let mut sites = BTreeMap::new();
    for unit in modules {
        let mut ast = unit.ast.clone();
        ast.renumber_observed(&mut next, &mut |_, _| {}, &mut |expression| {
            let Some(Res::Fn { module: target, name, is_extern: false, .. }) =
                program.resolutions.get(expression.id as usize) else { return; };
            let ExprKind::Call { callee, .. } = &expression.kind else { return; };
            match &callee.kind {
                ExprKind::Ident(spelling) if spelling == name && *target == unit.id => {}
                ExprKind::Field { base, name: spelling } if spelling == name => {
                    let ExprKind::Ident(alias) = &base.kind else { return; };
                    if !unit.source_file_aliases.contains(alias) || unit.aliases.get(alias) != Some(target) { return; }
                }
                _ => return,
            }
            let Some(token) = token_suffix(&unit.source, callee.span, name) else { return; };
            sites.insert(expression.id, CallSite { module: unit.id, target: *target, name: name.clone(), token });
        });
    }
    sites
}

fn contains(span: Span, offset: usize) -> bool {
    span.start as usize <= offset && offset < span.end as usize
}

fn used_ident(source: &Arc<SourceFile>, name: &str) -> bool {
    let mut ranges = vec![(source.code_start(), source.text.len())];
    while let Some((start, end)) = ranges.pop() {
        for token in lexer::lex_range(source.clone(), start, end).0 {
            match token.kind {
                TokenKind::Ident(value) if value == name => return true,
                TokenKind::Str(parts) => ranges.extend(parts.into_iter().filter_map(|part| {
                    let StrPart::Expr(_, span) = part else { return None; };
                    Some((span.start as usize, span.end as usize))
                })),
                _ => {}
            }
        }
    }
    false
}

fn validate_name(name: &str) -> bool {
    if name.is_empty() || name.len() > MAX_NAME_BYTES || matches!(name, "_" | "main" | "self")
        || checker::is_builtin_namespace(name) || Type::from_name(name).is_some()
    { return false; }
    token_suffix(&SourceFile::new("rename-target.wang", name), Span::new(0, name.len()), name).is_some()
}

fn matching_ids(
    program: &CheckedProject, target: usize, name: &str,
    captured: &BTreeMap<ExprId, CallSite>,
) -> Result<BTreeSet<ExprId>, Refusal> {
    let mut ids = BTreeSet::new();
    for (id, resolution) in program.resolutions.iter().enumerate() {
        match resolution {
            Res::Fn { module, name: found, .. } if *module == target && found == name => {
                let id = id as ExprId;
                if ids.len() >= MAX_EDITS - 1 || !captured.get(&id).is_some_and(|site|
                    site.target == target && site.name == name
                ) { return Err(SCOPE); }
                ids.insert(id);
            }
            Res::FnRef { module, name: found } | Res::Extension { module, name: found }
                if *module == target && found == name => return Err(SCOPE),
            // A string-based reflection contract is outside direct-call
            // binding proof, even when the selected name isn't a literal.
            Res::Builtin { name } if name.starts_with("Reflect.") => return Err(SCOPE),
            _ => {}
        }
    }
    Ok(ids)
}

fn prove_source_coverage(
    modules: &[ModuleUnit], owner: usize, name: &str, resolved: &BTreeSet<ExprId>,
    captured: &BTreeMap<ExprId, CallSite>,
) -> Result<(), Refusal> {
    let covered = resolved.iter().map(|id| {
        let site = captured.get(id).ok_or(SCOPE)?;
        Ok((site.module, site.token.start, site.token.end))
    }).collect::<Result<BTreeSet<_>, Refusal>>()?;
    let mut next = 0;
    for unit in modules {
        let mut ast = unit.ast.clone();
        let mut unproved = false;
        ast.renumber_observed(&mut next, &mut |_, _| {}, &mut |expression| {
            // The ordinary check does not bind bodies of every template
            // (e.g. uninstantiated generic methods). Never silently omit
            // a possible old use, even when both whole-graph checks pass.
            let candidate = match &expression.kind {
                ExprKind::Ident(spelling) => unit.id == owner && spelling == name,
                ExprKind::Field { base, name: spelling } if spelling == name => {
                    let ExprKind::Ident(alias) = &base.kind else { return; };
                    unit.source_file_aliases.contains(alias) && unit.aliases.get(alias) == Some(&owner)
                }
                _ => false,
            };
            if candidate && !token_suffix(&unit.source, expression.span, name)
                .is_some_and(|span| covered.contains(&(unit.id, span.start, span.end)))
            {
                unproved = true;
            }
        });
        if unproved { return Err(SCOPE); }
    }
    Ok(())
}

struct SelectedSymbol {
    owner: usize,
    name: String,
    token: Span,
    is_pub: bool,
    program: CheckedProject,
    captured: BTreeMap<ExprId, CallSite>,
}

fn is_sha256_pin(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn hash_field(hash: &mut Sha256, value: impl AsRef<[u8]>) {
    let value = value.as_ref();
    hash.update((value.len() as u64).to_le_bytes());
    hash.update(value);
}

fn hash_count(hash: &mut Sha256, value: usize) {
    hash_field(hash, (value as u64).to_le_bytes());
}

// The checked declaration is the identity, not the cursor, displayed name,
// transient module ordinal or a cross-version ID. It expires with this graph.
fn snapshot_symbol_id(base: &Snapshot, symbol: &SelectedSymbol) -> String {
    let mut hash = Sha256::new();
    hash.update(b"wang-refactor-snapshot-symbol/1\0");
    hash_field(&mut hash, base.sha.as_bytes());
    hash_field(&mut hash, b"free-function");
    hash_field(&mut hash, base.names[symbol.owner].as_bytes());
    hash_count(&mut hash, symbol.token.start as usize);
    hash_count(&mut hash, symbol.token.end as usize);
    hash_field(&mut hash, symbol.name.as_bytes());
    format!("wref1:{}", hex(&hash.finalize()))
}

// Already-bounded, ordered checked edits. Do not hash JSON, command spelling,
// patch presentation, or an absolute path; they aren't part of the change.
fn rename_plan_sha256(
    snapshot: &str, symbol: &str, old: &str, replacement: &str, files: &[PlannedFile],
) -> String {
    let mut hash = Sha256::new();
    hash.update(b"wang-refactor-rename-plan/1\0");
    for value in [snapshot, symbol, old, replacement] {
        hash_field(&mut hash, value.as_bytes());
    }
    hash_count(&mut hash, files.len());
    for file in files {
        for value in [&file.path, &file.base_sha256, &file.result_sha256] {
            hash_field(&mut hash, value.as_bytes());
        }
        hash_count(&mut hash, file.edits.len());
        for edit in &file.edits {
            hash_count(&mut hash, edit.start);
            hash_count(&mut hash, edit.end);
            hash_field(&mut hash, edit.old.as_bytes());
            hash_field(&mut hash, edit.replacement.as_bytes());
        }
    }
    hex(&hash.finalize())
}

fn open_snapshot(project: &Path, expected: Option<&str>) -> Result<(LocalWorkspaceRoot, Snapshot), Refusal> {
    if expected.is_some_and(|value| !is_sha256_pin(value)) {
        return Err(INPUT);
    }
    let root = LocalWorkspaceRoot::open(project).map_err(|_| INPUT)?;
    let base = snapshot(&root)?;
    if expected.is_some_and(|pin| pin != base.sha) { return Err(STALE); }
    Ok((root, base))
}

fn ensure_current(project: &Path, root: &LocalWorkspaceRoot, base: &Snapshot) -> Result<(), Refusal> {
    let observed_root = LocalWorkspaceRoot::open(project).map_err(|_| STALE)?;
    if observed_root.path() != root.path() || snapshot(&observed_root).map_err(|_| STALE)?.sha != base.sha {
        return Err(STALE);
    }
    Ok(())
}

fn snapshot_inputs(base: &Snapshot) -> Vec<SnapshotInput> {
    let mut inputs = vec![
        SnapshotInput { path: "wang.toml".into(), sha256: Some(hex(&base.manifest_sha)) },
        SnapshotInput { path: "wang.lock".into(), sha256: base.lock_sha.as_ref().map(|sha| hex(sha)) },
    ];
    inputs.extend(base.loaded.modules.iter().map(|module| SnapshotInput {
        path: base.names[module.id].clone(), sha256: Some(hex(&Sha256::digest(module.source.text.as_bytes()))),
    }));
    inputs.sort_by(|a, b| a.path.cmp(&b.path));
    inputs
}

fn select_symbol(base: &Snapshot, file: &str, offset: usize) -> Result<SelectedSymbol, Refusal> {
    let input = base.names.iter().position(|path| path == file).ok_or(SITE)?;
    let modules = &base.loaded.modules;
    if !modules[input].source.text.is_char_boundary(offset) { return Err(SITE); }
    let program = check(modules.clone(), &base.loaded).map_err(|_| CHECK)?;
    let captured = calls(modules, &program);
    let mut selected = BTreeSet::new();
    for item in &modules[input].ast.items {
        if let Item::Fn(decl) = item {
            if decl_span(&modules[input].source, decl).is_some_and(|span| contains(span, offset)) {
                selected.insert((input, decl.name.as_str()));
            }
        }
    }
    selected.extend(captured.values().filter(|site| site.module == input && contains(site.token, offset))
        .map(|site| (site.target, site.name.as_str())));
    if selected.len() != 1 { return Err(SITE); }
    let (owner, name) = selected.into_iter().next().ok_or(SITE)?;
    let checked_key = format!("m{owner}::{name}");
    let checked = program.functions.get(&checked_key).ok_or(SCOPE)?;
    let (decl, token) = modules[owner].ast.items.iter().find_map(|item| {
        let Item::Fn(decl) = item else { return None; };
        if decl.name != name { return None; }
        decl_span(&modules[owner].source, decl).map(|token| (decl, token))
    }).ok_or(SCOPE)?;
    if name == "main" || name.len() > MAX_NAME_BYTES || checked.is_extern || checked.is_async
        || checked.generic_instance.is_some() || checked.module != owner || checked.name != name
        || decl.body.is_none() || decl.is_async || !decl.type_params.is_empty()
        || !decl.annotations.is_empty() || (owner == base.loaded.entry && decl.is_pub)
    {
        return Err(SCOPE);
    }
    let name = name.to_owned();
    let is_pub = checked.is_pub;
    Ok(SelectedSymbol { owner, name, token, is_pub, program, captured })
}

fn proven_call_ids(base: &Snapshot, symbol: &SelectedSymbol) -> Result<BTreeSet<ExprId>, Refusal> {
    let ids = matching_ids(&symbol.program, symbol.owner, &symbol.name, &symbol.captured)?;
    prove_source_coverage(&base.loaded.modules, symbol.owner, &symbol.name, &ids, &symbol.captured)?;
    Ok(ids)
}

/// Find precisely the declaration and direct calls that a complete rename
/// would need to edit in this graph. No replacement is guessed or checked.
pub fn find_usages(
    project: &Path, file: &str, offset: usize, expected: Option<&str>,
) -> Result<UsageReport, Refusal> {
    if path_label(Path::new(file)).as_deref() != Some(file) { return Err(INPUT); }
    let (root, base) = open_snapshot(project, expected)?;
    let symbol = select_symbol(&base, file, offset)?;
    let ids = proven_call_ids(&base, &symbol)?;
    let site_at = |module: usize, span: Span| SymbolSite {
        path: base.names[module].clone(), start: span.start as usize, end: span.end as usize,
    };
    let declaration = site_at(symbol.owner, symbol.token);
    let mut usages = ids.into_iter().map(|id| {
        let site = symbol.captured.get(&id).ok_or(SCOPE)?;
        Ok(site_at(site.module, site.token))
    }).collect::<Result<Vec<_>, Refusal>>()?;
    usages.sort_unstable_by(|a, b| (a.path.as_str(), a.start, a.end).cmp(&(b.path.as_str(), b.start, b.end)));
    if usages.windows(2).any(|rows| rows[0].path == rows[1].path && rows[0].end > rows[1].start)
        || usages.iter().any(|use_site| use_site.path == declaration.path
            && use_site.start < declaration.end && declaration.start < use_site.end)
    {
        return Err(SCOPE);
    }
    ensure_current(project, &root, &base)?;
    let inputs = snapshot_inputs(&base);
    let snapshot_symbol_id = snapshot_symbol_id(&base, &symbol);
    Ok(UsageReport {
        scope: LOCAL_SCOPE, snapshot_sha256: base.sha, snapshot_symbol_id,
        inputs, name: symbol.name, declaration, usages,
    })
}

#[derive(Clone, Copy)]
enum PatchMode {
    Preview,
    Single,
    Multi,
}

/// Plan but do not apply one symbol rename in the exact checked source graph.
/// The caller owns a trusted local package with no concurrent redirection.
pub fn plan_rename(
    project: &Path, file: &str, offset: usize, replacement: &str, expected: Option<&str>,
) -> Result<RenamePlan, Refusal> {
    prepare_rename(project, file, offset, replacement, expected, None, PatchMode::Preview)
        .map(|(plan, _)| plan)
}

/// Preview a rename only for the exact selection previously reported in
/// the same checked snapshot. This is not lookup by ID or edit permission.
pub fn plan_rename_with_symbol(
    project: &Path, file: &str, offset: usize, replacement: &str,
    expected_snapshot: &str, expected_symbol: &str,
) -> Result<RenamePlan, Refusal> {
    prepare_rename(project, file, offset, replacement, Some(expected_snapshot),
        Some(expected_symbol), PatchMode::Preview).map(|(plan, _)| plan)
}

/// Rebuild one previously previewed semantic rename and hand it off as a
/// bounded text diff. This never applies the result or authorizes external
/// application later. Reuse the exact selector and replacement reviewed in
/// the preview; the required fingerprint identifies the original snapshot.
pub fn rename_patch(
    project: &Path, file: &str, offset: usize, replacement: &str, expected: &str,
) -> Result<Vec<u8>, Refusal> {
    checked_rename_patch(project, file, offset, replacement, expected, None, PatchMode::Single)
}

/// Export one checked local rename as a deterministic, bounded multi-file
/// text patch. The same snapshot and symbol proof apply; no file is edited.
pub fn rename_patch_multi(
    project: &Path, file: &str, offset: usize, replacement: &str, expected: &str,
) -> Result<Vec<u8>, Refusal> {
    checked_rename_patch(project, file, offset, replacement, expected, None, PatchMode::Multi)
}

/// Hand off the exact previously checked change, not only the same source
/// graph. This is still a read-only patch producer and grants no write.
pub fn rename_patch_with_plan(
    project: &Path, file: &str, offset: usize, replacement: &str, expected_snapshot: &str,
    expected_plan: &str, multi_file: bool,
) -> Result<Vec<u8>, Refusal> {
    let mode = if multi_file { PatchMode::Multi } else { PatchMode::Single };
    checked_rename_patch(project, file, offset, replacement, expected_snapshot, Some(expected_plan), mode)
}

fn checked_rename_patch(
    project: &Path, file: &str, offset: usize, replacement: &str, expected: &str,
    expected_plan: Option<&str>, mode: PatchMode,
) -> Result<Vec<u8>, Refusal> {
    if !is_sha256_pin(expected) { return Err(STALE); }
    if expected_plan.is_some_and(|pin| !is_sha256_pin(pin)) { return Err(PLAN_MISMATCH); }
    let (plan, rendered) = prepare_rename(project, file, offset, replacement, Some(expected), None, mode)
        .map_err(|error| {
            if matches!(mode, PatchMode::Multi) && error.code == patch::HANDOFF.code {
                patch::MULTI_HANDOFF
            } else {
                error
            }
        })?;
    if expected_plan.is_some_and(|pin| pin != plan.plan_sha256.as_str()) {
        return Err(PLAN_MISMATCH);
    }
    rendered.ok_or(if matches!(mode, PatchMode::Multi) { patch::MULTI_HANDOFF } else { patch::HANDOFF })
}

fn prepare_rename(
    project: &Path, file: &str, offset: usize, replacement: &str, expected: Option<&str>,
    expected_symbol: Option<&str>, mode: PatchMode,
) -> Result<(RenamePlan, Option<Vec<u8>>), Refusal> {
    if path_label(Path::new(file)).as_deref() != Some(file) { return Err(INPUT); }
    if !validate_name(replacement) { return Err(NAME); }
    let (root, base) = open_snapshot(project, expected)?;
    if expected_symbol.is_some_and(|pin| !pin.strip_prefix("wref1:").is_some_and(is_sha256_pin)) {
        return Err(SYMBOL_MISMATCH);
    }
    let symbol = select_symbol(&base, file, offset)?;
    let snapshot_symbol_id = snapshot_symbol_id(&base, &symbol);
    if expected_symbol.is_some_and(|pin| pin != snapshot_symbol_id.as_str()) {
        return Err(SYMBOL_MISMATCH);
    }
    let owner = symbol.owner;
    let name = symbol.name.as_str();
    let token = symbol.token;
    let modules = &base.loaded.modules;
    if name == replacement || modules.iter().any(|unit| used_ident(&unit.source, replacement)) {
        return Err(NAME);
    }
    let prior = proven_call_ids(&base, &symbol)?;
    let checked_key = format!("m{owner}::{name}");
    let mut edits = BTreeMap::<usize, Vec<RawEdit>>::new();
    let edit = |span: Span| RawEdit {
        start: span.start as usize, end: span.end as usize,
        old: name.to_owned(), replacement: replacement.to_owned(),
    };
    edits.entry(owner).or_default().push(edit(token));
    for id in &prior {
        let site = symbol.captured.get(id).ok_or(SCOPE)?;
        edits.entry(site.module).or_default().push(edit(site.token));
    }
    if matches!(mode, PatchMode::Single) && edits.len() != 1 { return Err(patch::HANDOFF); }
    let mut edits = edits.into_iter().collect::<Vec<_>>();
    if matches!(mode, PatchMode::Multi) {
        edits.sort_unstable_by(|(a, _), (b, _)| base.names[*a].cmp(&base.names[*b]));
    }
    let mut overlay = modules.clone();
    let mut files = Vec::new();
    let mut rendered = (!matches!(mode, PatchMode::Preview)).then(Vec::new);
    let mut bytes: usize = modules.iter().map(|module| module.source.text.len()).sum();
    for (id, source_edits) in edits {
        let (file, replaced) = plan_file(&base.names[id], &modules[id].source.text, source_edits).map_err(|_| BOUNDS)?;
        bytes = (bytes - modules[id].source.text.len()).checked_add(replaced.len()).ok_or(BOUNDS)?;
        if bytes > loader::REFACTOR_INPUT_BYTES { return Err(BOUNDS); }
        if let Some(out) = &mut rendered {
            patch::render_into(out, &file, &modules[id].source.text, &replaced)?;
        }
        let source = SourceFile::new(modules[id].source.path.clone(), replaced);
        let (ast, diagnostics) = parser::parse_file(source.clone());
        if has_errors(&diagnostics) { return Err(PATCH); }
        overlay[id].source = source;
        overlay[id].ast = ast;
        files.push(file);
    }
    let checked_overlay = check(overlay.clone(), &base.loaded).map_err(|_| PATCH)?;
    let key = format!("m{owner}::{replacement}");
    if !checked_overlay.functions.get(&key).is_some_and(|after|
        after.module == owner && after.name == replacement && after.is_pub == symbol.is_pub
    ) || checked_overlay.functions.contains_key(&checked_key)
        || !matching_ids(&checked_overlay, owner, replacement, &calls(&overlay, &checked_overlay))
            .is_ok_and(|after| after == prior)
    {
        return Err(PATCH);
    }
    ensure_current(project, &root, &base)?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let inputs = snapshot_inputs(&base);
    let plan_sha256 = rename_plan_sha256(&base.sha, &snapshot_symbol_id, name, replacement, &files);
    Ok((RenamePlan {
        scope: LOCAL_SCOPE,
        snapshot_sha256: base.sha, snapshot_symbol_id, plan_sha256,
        inputs, declaration_file: base.names[owner].clone(),
        declaration_start: token.start as usize, declaration_end: token.end as usize,
        old: name.to_owned(), replacement: replacement.to_owned(), files,
    }, rendered))
}
