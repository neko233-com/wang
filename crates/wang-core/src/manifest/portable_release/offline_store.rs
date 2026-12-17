//! Ordinary shared-store import, project checking and read-only enable preview.
//! Account approval is independent; there is no lock writer or launch path here.
use super::{
    account_policy::{AccountPolicyLease, PendingAccountRelease, VerifiedAccountPolicyRead},
    offline_input::HeldBundleInput,
    portable_name, ExplicitProjectEnable, GitModuleRoute, GitReleaseClaims, PortableHttpsOrigin,
    ProjectBindingPlan, ProjectLockSnapshot, Refusal,
};
use crate::{
    driver::check_prepared_offline_leaf,
    loader::{PreparedLockedOfflineLeaf, PreparedOfflineEnablePreview, PreparedOfflineLeaf},
    manifest::store::{BeginTreePublish, ContentId, HeldModuleTree, ModuleTreeManifest, StoreNamespace, StoreRootConfig},
    project::LocalWorkspaceRoot,
    source::Diagnostic,
};

#[derive(Debug)]
pub(crate) enum OfflineStoreRefusal {
    Approval(Refusal),
    Content,
    Store,
    ExistingProjectLock,
    Check(Vec<Diagnostic>),
}

/// Neither content nor these exact release fingerprints grant activation.
/// In particular this receipt is not an ApprovedGitRelease or binding plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct VerifiedImport {
    pub(crate) content: ContentId,
    pub(crate) release_sha256: [u8; 32],
}

pub(crate) enum ImportOutcome {
    /// Exact verified incumbent; no payload opener was called.
    Reused(VerifiedImport),
    /// The checked exact object observed through an acquired writer
    /// lease. Do not infer that this call (rather than an incumbent) wrote it.
    VerifiedUnderLease(VerifiedImport),
    /// No waiting, second reservation, input open or fallback.
    Busy,
}

pub(crate) struct PreparedOfflineImport<'lease> {
    manifest: ModuleTreeManifest,
    pending: PendingAccountRelease<'lease>,
}

/// Treat the bundle header and source metadata as claims. A separate
/// observed operator row must match the complete release transcript;
/// recording its intent neither opens content nor touches the store.
pub(crate) fn prepare_offline_import<'lease>(
    observed: &VerifiedAccountPolicyRead<'lease>, claims: GitReleaseClaims, canonical_header: &[u8],
) -> Result<PreparedOfflineImport<'lease>, OfflineStoreRefusal> {
    let manifest = ModuleTreeManifest::parse_header(canonical_header)
        .map_err(|_| OfflineStoreRefusal::Content)?;
    if manifest.content_id().as_bytes() != &claims.tree { return Err(OfflineStoreRefusal::Content); }
    let pending = observed.check_claims(claims).map_err(OfflineStoreRefusal::Approval)?;
    Ok(PreparedOfflineImport { manifest, pending })
}

impl PreparedOfflineImport<'_> {
    /// Real held input and policy must be physically disjoint from the
    /// independently authorized store before any digest lookup or lease.
    pub(super) fn verify_and_import(
        self, current: &VerifiedAccountPolicyRead<'_>, store: &StoreNamespace,
        bundle: HeldBundleInput,
    ) -> Result<ImportOutcome, OfflineStoreRefusal> {
        current.require_separate_store(store).map_err(OfflineStoreRefusal::Approval)?;
        bundle.require_disjoint_store(store, &self.manifest).map_err(|_| OfflineStoreRefusal::Store)?;
        let reviewed = self.pending.recheck(current).map_err(OfflineStoreRefusal::Approval)?;
        let content = self.manifest.content_id();
        if reviewed.pin().content_digest() != content.as_bytes() { return Err(OfflineStoreRefusal::Content); }
        let receipt = VerifiedImport { content, release_sha256: *reviewed.pin().release_sha256() };
        match store.try_begin_publish(content).map_err(|_| OfflineStoreRefusal::Store)? {
            BeginTreePublish::Busy => Ok(ImportOutcome::Busy),
            BeginTreePublish::Existing(tree) => {
                if tree.content_id() != content { return Err(OfflineStoreRefusal::Content); }
                Ok(ImportOutcome::Reused(receipt))
            }
            BeginTreePublish::Acquired(lease) => {
                let tree = lease.publish(&self.manifest, || bundle.into_payload())
                    .map_err(|_| OfflineStoreRefusal::Store)?;
                if tree.content_id() != content { return Err(OfflineStoreRefusal::Content); }
                Ok(ImportOutcome::VerifiedUnderLease(receipt))
            }
        }
    }
}

/// Explicit claims only; nothing here substitutes for an actual account
/// approval, a verified immutable store member or an admitted local project.
pub(crate) struct ModuleEnablePlan<'a> {
    pub project: &'a std::path::Path,
    pub alias: &'a str,
    pub profile: Option<&'a str>,
    pub origin: &'a str,
    pub subdir: &'a str,
    pub module: &'a str,
    pub version: &'a str,
    pub raw_tag: &'a str,
    pub commit: &'a str,
    pub content_id: &'a str,
    pub release_sha256: &'a str,
}

#[derive(Debug)]
pub(crate) enum ModuleEnablePlanError {
    Claims, Approval, Store, Project(Vec<Diagnostic>), Output,
}

/// Check one explicitly selected, already imported leaf and render a portable
/// V5 candidate. No policy, store or project mutation, fetch, execution or
/// activation; the sink runs while audited input custody remains live.
pub(crate) fn plan_local_module_enable(
    request: ModuleEnablePlan<'_>, output: impl FnOnce(&str) -> std::io::Result<()>,
) -> Result<(), ModuleEnablePlanError> {
    use ModuleEnablePlanError as Error;
    if !portable_name(request.alias, false) || crate::builtin_packages::lookup(request.alias).is_some()
        || request.profile.is_some_and(|profile| profile.is_empty() || profile.len() > 64)
    { return Err(Error::Claims); }
    let project_error = |message| Error::Project(vec![Diagnostic::error_code(None, crate::Span::default(),
        "E_STORE_MODULE_SCOPE", message)]);
    let origin = PortableHttpsOrigin::parse(request.origin).map_err(|_| Error::Claims)?;
    let route = GitModuleRoute::new(origin, request.subdir, request.module, request.version).map_err(|_| Error::Claims)?;
    let content = ContentId::parse(request.content_id).map_err(|_| Error::Claims)?;
    let mut expected = [0; 32];
    if request.release_sha256.len() != 64 || !request.release_sha256.bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        || hex::decode_to_slice(request.release_sha256, &mut expected).is_err() || expected == [0; 32]
    { return Err(Error::Claims); }
    let claims = GitReleaseClaims::new(route.clone(), &route.stable_ref(), request.raw_tag,
        request.commit, *content.as_bytes()).map_err(|_| Error::Claims)?;

    if claims.transcript_sha256() != expected { return Err(Error::Claims); }
    let project = LocalWorkspaceRoot::open(request.project).map_err(project_error)?;
    if !std::fs::symlink_metadata(project.path().join("wang.lock"))
        .is_err_and(|err| err.kind() == std::io::ErrorKind::NotFound)
    {
        return Err(Error::Project(vec![Diagnostic::error_code(None, crate::Span::default(),
            "E_STORE_MODULE_LOCK", "enable preview requires an absent wang.lock")]));
    }
    let policy = AccountPolicyLease::open_current_route(&route).map_err(|_| Error::Approval)?;
    let first = policy.observe().map_err(|_| Error::Approval)?;
    let pending = first.check_claims(claims).map_err(|_| Error::Approval)?;
    let config = StoreRootConfig::capture().map_err(|_| Error::Store)?;
    // Existing-only namespace admission; no path or bundle grants trust.
    let store = StoreNamespace::open_prepared_private(&config, &project).map_err(|_| Error::Store)?;
    first.require_separate_store(&store).map_err(|_| Error::Approval)?;
    let tree = store.open(content).map_err(|_| Error::Store)?;
    let current = policy.observe().map_err(|_| Error::Approval)?;
    current.require_separate_tree(&tree).map_err(|_| Error::Approval)?;
    let approved = pending.recheck(&current).map_err(|_| Error::Approval)?;
    let explicit = ExplicitProjectEnable { alias: request.alias, exact_route: &route,
        exact_release_sha256: &expected };
    let prepared = PreparedOfflineEnablePreview::prepare(project, request.profile, explicit, approved, &tree)
        .map_err(Error::Project)?;
    let preview = prepared.checked_lock_preview(|| {
        let denied = |_: Refusal| vec![Diagnostic::error_code(None, crate::Span::default(),
            "E_STORE_MODULE_APPROVAL", "module account approval was not freshly re-observed")];
        let latest = policy.observe().map_err(denied)?;
        latest.require_separate_tree(&tree).map_err(denied)?;
        latest.require_separate_bundle_parent(prepared.project_directory()).map_err(denied)?;
        pending.recheck(&latest).map_err(denied)?;
        Ok(())
    }).map_err(Error::Project)?;
    let result = output(&preview).map_err(|_| Error::Output);
    drop(prepared); // Retain actual project and source handle custody through stdout.
    result
}

/// A different exact operator decision enables one known disjoint project
/// for the narrow ordinary check. An import receipt cannot enter this route.
/// No legacy lock is reinterpreted as the future portable lock protocol.
/// The checked consumer reproves actual absence and the held readset.
pub(crate) fn check_explicit_offline_project(
    pending: PendingAccountRelease<'_>, current: &VerifiedAccountPolicyRead<'_>,
    project: LocalWorkspaceRoot, profile: Option<&str>, snapshot: ProjectLockSnapshot,
    request: ExplicitProjectEnable<'_>, tree: &HeldModuleTree<'_>,
) -> Result<(), OfflineStoreRefusal> {
    if snapshot.existing_lock.is_some() { return Err(OfflineStoreRefusal::ExistingProjectLock); }
    current.require_separate_tree(tree).map_err(OfflineStoreRefusal::Approval)?;
    let approved = pending.recheck(current).map_err(OfflineStoreRefusal::Approval)?;
    let binding = ProjectBindingPlan::prepare(snapshot, request, approved)
        .map_err(OfflineStoreRefusal::Approval)?;
    let prepared = PreparedOfflineLeaf::prepare(project, profile, binding, approved, tree)
        .map_err(OfflineStoreRefusal::Check)?;
    check_prepared_offline_leaf(&prepared).map_err(OfflineStoreRefusal::Check)
}

/// An explicitly selected project's existing typed lock is a consistency
/// constraint, never permission. The account issuer and held tree remain
/// independent. This path returns no checked executable and publishes nothing.
pub(crate) fn check_locked_offline_project<'lease>(
    pending: PendingAccountRelease<'lease>, current: &VerifiedAccountPolicyRead<'lease>,
    reobserve: impl FnOnce() -> Result<VerifiedAccountPolicyRead<'lease>, Refusal>,
    project: LocalWorkspaceRoot, profile: Option<&str>, snapshot: ProjectLockSnapshot,
    request: ExplicitProjectEnable<'_>, tree: &HeldModuleTree<'_>,
) -> Result<(), OfflineStoreRefusal> {
    current.require_separate_tree(tree).map_err(OfflineStoreRefusal::Approval)?;
    let approval = pending.recheck(current).map_err(OfflineStoreRefusal::Approval)?;
    let plan = ProjectBindingPlan::prepare(snapshot, request, approval).map_err(OfflineStoreRefusal::Approval)?;
    let locked = PreparedLockedOfflineLeaf::prepare(project, profile, plan, approval, tree)
        .map_err(OfflineStoreRefusal::Check)?;
    locked.check(|| {
        let denied = |_: Refusal| vec![Diagnostic::error_code(None, crate::Span::default(),
            "E_STORE_MODULE_APPROVAL", "locked module account approval was not freshly re-observed")];
        let latest = reobserve().map_err(denied)?;
        latest.require_separate_tree(tree).map_err(denied)?;
        pending.recheck(&latest).map_err(denied)?;
        Ok(())
    }).map_err(OfflineStoreRefusal::Check)
}

#[cfg(test)]
mod held_enable_boundary_tests {
    use super::*;

    #[test]
    fn private_enable_preview_rejects_wrong_transcript_before_any_path() {
        let raw_tag = "1".repeat(40);
        let commit = "2".repeat(40);
        let content_id = "3".repeat(64);
        let release_sha256 = "4".repeat(64);
        let request = ModuleEnablePlan { project: std::path::Path::new("not-opened"),
            alias: "example", profile: None, origin: "https://example.org/studio/mods",
            subdir: "libs/example", module: "example", version: "1.2.3",
            raw_tag: &raw_tag, commit: &commit, content_id: &content_id,
            release_sha256: &release_sha256 };
        assert!(matches!(plan_local_module_enable(request, |_| panic!("must not emit a refusal")),
            Err(ModuleEnablePlanError::Claims)));
    }
}
