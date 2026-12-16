//! Carry the checked ABI2 policy for the ordinary CLI and explicit Rust archive
//! owner, not every archive consumer. Image identity still commits in the VM.
use super::*;

mod embedding;
mod hosted;
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub use hosted::{HostedArchiveSession, HostedArchiveUpdate};
#[cfg(all(feature = "publisher-archives", target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(super) mod publisher;

impl PendingReload {
    pub(crate) fn offer_cli_archive(
        slot: &ReloadSlot,
        archive: crate::wanglib::ObservedArchive,
        notice: String,
    ) -> bool {
        let policy = ReloadPolicy::Archive(archive.package().runtime_capability_ceiling());
        Self::offer_archive_with_policy(slot, archive, Some(notice), policy)
    }

    pub(crate) fn offer_owned_archive(
        slot: &ReloadSlot,
        archive: crate::wanglib::ObservedArchive,
    ) -> bool {
        let policy = ReloadPolicy::Archive(archive.package().runtime_capability_ceiling());
        Self::offer_archive_with_policy(slot, archive, None, policy)
    }
}

impl<H: Host> Vm<H> {
    /// Install the first CLI-watched image and its ceiling atomically.
    #[doc(hidden)]
    pub fn load_cli_observed_archive(
        &mut self,
        archive: crate::wanglib::ObservedArchive,
    ) -> Result<(), Vec<Diagnostic>> {
        let policy = ReloadPolicy::Archive(archive.package().runtime_capability_ceiling());
        let (program, image) = archive.into_program();
        self.load_with_image(program, false, policy, Some(image))
    }

    /// Install an already checked package for the explicit non-watching Rust owner.
    #[cfg(not(target_arch = "wasm32"))]
    #[doc(hidden)]
    pub fn load_owned_archive_package(
        &mut self,
        package: crate::wanglib::LibPackage,
    ) -> Result<(), LoadFailure> {
        let policy = ReloadPolicy::Archive(package.runtime_capability_ceiling());
        self.load_for_owned_archive_with_image(package.program, policy, None)
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests;

#[cfg(all(test, target_os = "windows", panic = "unwind"))]
mod stamp_tests;
