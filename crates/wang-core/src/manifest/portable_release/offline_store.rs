//! Private ordinary shared-store import and explicit project check handoffs.
//! There is no account issuer, public switch, lock writer or launch path here.
use super::{
    account_policy::{PendingAccountRelease, VerifiedAccountPolicyRead},
    offline_input::HeldBundleInput,
    ExplicitProjectEnable, GitReleaseClaims, ProjectBindingPlan, ProjectLockSnapshot, Refusal,
};
use crate::{
    driver::check_prepared_offline_leaf,
    loader::{PreparedLockedOfflineLeaf, PreparedOfflineLeaf},
    manifest::store::{BeginTreePublish, ContentId, HeldModuleTree, ModuleTreeManifest, StoreNamespace},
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
