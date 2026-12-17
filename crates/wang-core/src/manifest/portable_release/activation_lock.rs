//! Private project lock for one explicitly selected offline module.
//! The wire is a selection, not proof of provenance, installed custody,
//! project permission or a command to activate. Read-only locked checks use it.

use super::{ApprovedGitRelease, ProjectBindingPlan};
use crate::manifest::store::HeldModuleTree;
use serde::{Deserialize, Serialize};

// Distinct from the legacy versions and private V4 Git solving lock.
// The future caller must not downgrade an unknown lock to no lock.
const VERSION: u32 = 5;
pub(crate) const MAX_LOCK_BYTES: usize = 4 * 1024;

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ActivationLockRefusal {
    Format,
    ExactBinding,
    StaleProject,
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct ActivationLock {
    version: u32,
    offline_module: ActivationRow,
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct ActivationRow {
    alias: String,
    origin: String,
    subdir: String,
    module: String,
    version: String,
    full_ref: String,
    raw_tag: String,
    peeled_commit: String,
    content_id: String,
    release_sha256: String,
}

fn expected_row(
    plan: &ProjectBindingPlan, approved: &ApprovedGitRelease, tree: &HeldModuleTree<'_>,
) -> Result<ActivationLock, ActivationLockRefusal> {
    // The proof must come from the independent policy observation and actual
    // held tree, never from any row decoded from the project or bundle.
    let pin = approved.pin();
    if plan.pin() != pin || tree.content_id().as_bytes() != pin.content_digest() {
        return Err(ActivationLockRefusal::ExactBinding);
    }
    let route = pin.route();
    Ok(ActivationLock {
        version: VERSION,
        offline_module: ActivationRow {
            alias: plan.alias().to_owned(),
            origin: route.origin().as_str().to_owned(),
            subdir: route.subdir().to_owned(),
            module: route.module().to_owned(),
            version: route.version().to_owned(),
            full_ref: pin.full_ref().to_owned(),
            raw_tag: pin.raw_tag().to_owned(),
            peeled_commit: pin.commit().to_owned(),
            content_id: hex::encode(pin.content_digest()),
            release_sha256: hex::encode(pin.release_sha256()),
        },
    })
}

/// Describe the proposed row. This performs no publication and does not
/// substitute for checking the held project manifest, source and profile.
pub(crate) fn encode_proposed(
    plan: &ProjectBindingPlan, approved: &ApprovedGitRelease, tree: &HeldModuleTree<'_>,
) -> Result<String, ActivationLockRefusal> {
    let text = toml::to_string_pretty(&expected_row(plan, approved, tree)?)
        .map_err(|_| ActivationLockRefusal::Format)?;
    if text.len() > MAX_LOCK_BYTES { return Err(ActivationLockRefusal::Format); }
    Ok(text)
}

/// Accept only the one row identical to the independent exact selection.
/// The eventual caller must hold/resample the actual files and recheck
/// policy and source ownership; a successful comparison grants nothing.
pub(crate) fn verify_existing(
    lock_bytes: &[u8], manifest_bytes: &[u8],
    plan: &ProjectBindingPlan, approved: &ApprovedGitRelease, tree: &HeldModuleTree<'_>,
) -> Result<(), ActivationLockRefusal> {
    if lock_bytes.is_empty() || lock_bytes.len() > MAX_LOCK_BYTES {
        return Err(ActivationLockRefusal::Format);
    }
    let text = std::str::from_utf8(lock_bytes).map_err(|_| ActivationLockRefusal::Format)?;
    let found: ActivationLock = toml::from_str(text).map_err(|_| ActivationLockRefusal::Format)?;
    if found.version != VERSION { return Err(ActivationLockRefusal::Format); }
    plan.verify_current(manifest_bytes, Some(lock_bytes))
        .map_err(|_| ActivationLockRefusal::StaleProject)?;
    if found != expected_row(plan, approved, tree)? {
        return Err(ActivationLockRefusal::ExactBinding);
    }
    Ok(())
}
