use super::{error, scalar, worker, Candidate, Index, Intake, Service};
use crate::ast::{ExprKind, StrSeg};
use crate::manifest::Manifest;
use crate::{driver, stable_symbols, Diagnostic, Type};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::checker::CheckedProject;

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_FILES: usize = 1024;

/// Single-package input supplied by the owner, not proof of authorship.
/// Manifest, names and source bodies are owned UTF-8. All names are exact
/// virtual keys; no filesystem path or project discovery is consulted.
pub struct TrustedSnapshot {
    manifest: Manifest,
    files: Vec<(String, String)>,
    revision: [u8; 32],
}

fn part(hash: &mut Sha256, text: &str) {
    hash.update((text.len() as u64).to_le_bytes());
    hash.update(text.as_bytes());
}

fn invalid(message: impl Into<String>) -> Vec<Diagnostic> {
    error("E_SESSION_SNAPSHOT", message)
}

impl TrustedSnapshot {
    /// Accept 1..=1024 files and at most 16 MiB including names and manifest.
    /// Import reachability and checked declaration eligibility are verified
    /// on open or prepare, never by reading data outside this value.
    pub fn new(
        manifest_toml: String,
        mut files: Vec<(String, String)>,
    ) -> Result<Self, Vec<Diagnostic>> {
        if !(1..=MAX_FILES).contains(&files.len()) {
            return Err(invalid("expected 1 to 1024 trusted snapshot files"));
        }
        let mut size = manifest_toml.len();
        for (name, source) in &files {
            if !driver::snapshot_path(name) {
                return Err(invalid("expected a canonical relative .wang module name"));
            }
            size = size.checked_add(name.len()).and_then(|n| n.checked_add(source.len()))
                .filter(|&n| n <= MAX_BYTES)
                .ok_or_else(|| invalid("trusted snapshot exceeds 16 MiB"))?;
        }
        let manifest: Manifest = toml::from_str(&manifest_toml)
            .map_err(|e| invalid(format!("invalid snapshot manifest: {e}")))?;
        if !manifest.dependencies.is_empty() || manifest.build.is_some()
            || !manifest.modules.profiles.is_empty()
        {
            return Err(invalid("snapshot dependencies, build hooks and profiles are unsupported"));
        }
        files.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        if files.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            return Err(invalid("duplicate trusted snapshot file"));
        }
        let entry = &manifest.package.entry;
        if !driver::snapshot_path(entry) || !files.iter().any(|(n, _)| n == entry) {
            return Err(invalid("missing or noncanonical snapshot entry"));
        }
        let mut hash = Sha256::new();
        hash.update(b"WANG-TRUSTED-SNAPSHOT\x01");
        part(&mut hash, &manifest_toml);
        for (name, text) in &files {
            part(&mut hash, name);
            part(&mut hash, text);
        }
        Ok(Self { manifest, files, revision: hash.finalize().into() })
    }

    // A separate closed schema source, never installed in a request VM.
    pub(super) fn check_configuration_schema(
        self,
    ) -> Result<(Arc<CheckedProject>, String, String), Vec<Diagnostic>> {
        let Self { manifest, files, .. } = self;
        let allowed = BTreeSet::new();
        let program = driver::check_snapshot(&manifest.package.entry, &files, Some(&allowed))?;
        if program.structs.len() != 1 || !program.globals.is_empty() || !program.functions.is_empty()
            || !program.enums.is_empty() || !program.interfaces.is_empty()
            || program.referenced_capabilities().next().is_some()
        {
            return Err(error("E_SESSION_CONFIG", "expected one data-only configuration declaration"));
        }
        let (package, _) = stable_symbols::snapshot_exports(&program, &manifest)?;
        Ok((program, package, manifest.package.entry))
    }

    pub(super) fn check(self, intake: Intake) -> Result<Candidate, Vec<Diagnostic>> {
        let Self { manifest, files, revision } = self;
        let policy = &manifest.modules;
        let allowed = match intake {
            Intake::Trusted => (!policy.is_default()).then(|| policy.effective_allow(None)),
            Intake::PreviewWorker => Some(BTreeSet::new()),
            Intake::RequestService => Some(
                [worker::CLOCK_MODULE].into_iter()
                    .filter(|&module| policy.is_allowed(module, None)).map(str::to_owned).collect(),
            ),
        };
        let program = driver::check_snapshot(&manifest.package.entry, &files, allowed.as_ref())?;
        let (package, exports) = stable_symbols::snapshot_exports(&program, &manifest)?;
        if exports.is_empty() {
            return Err(invalid("expected at least one @WangSymbol service function"));
        }
        if program.functions.values().any(|f| f.is_extern || f.dll.is_some()) {
            return Err(invalid("external bindings are unsupported in a trusted session"));
        }
        match intake {
            Intake::Trusted => {}
            Intake::PreviewWorker => worker::check(&program, exports.len())?,
            Intake::RequestService => worker::check_request(&program, exports.len())?,
        }
        let mut services = BTreeMap::new();
        for (id, def) in exports {
            if def.body.is_none() || def.is_async || !def.type_params.is_empty()
                || def.is_specialization_template() || def.generic_instance.is_some()
                || !def.take_params.is_empty() || !def.mutable_params.is_empty()
                || def.params.iter().any(|(_, ty)| !scalar::supported(ty))
                || (def.ret != Type::Void && !scalar::supported(&def.ret))
            {
                return Err(error("E_SESSION_EXPORT", format!("unsupported service {id}")));
            }
            // These are the exact checked coordinates for this graph only.
            // No display-name search, previous module number or archive key.
            services.insert(id, Service {
                module: def.module,
                name: def.name.clone(),
                params: def.params.iter().map(|(_, t)| t.clone()).collect(),
                result: def.ret.clone(),
            });
        }
        let mut hot = BTreeMap::new();
        for global in program.globals_in_initialization_order() {
            let passive = match global.init.as_ref().map(|expr| &expr.kind) {
                None | Some(ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Float(_)
                    | ExprKind::Bool(_)) => true,
                Some(ExprKind::Str(parts)) => parts.iter().all(|p| matches!(p, StrSeg::Text(_))),
                _ => false,
            };
            if !passive || !scalar::supported(&global.ty) {
                return Err(error("E_SESSION_STATE", format!(
                    "global {} needs a plain scalar type and no initializer or a direct literal",
                    global.name,
                )));
            }
            if global.hot {
                let module = &program.modules[global.module];
                let key = (module.path.clone(), global.name.clone());
                hot.insert(key, (global.ty.clone(), global.mutable));
            }
        }
        Ok(Candidate {
            program,
            allowed,
            revision,
            index: Index { package, entry: manifest.package.entry, services, hot },
        })
    }
}
