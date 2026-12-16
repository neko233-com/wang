//! Carry the checked ABI2 policy through the ordinary CLI installation, not
//! through every archive consumer. The image identity still commits in the VM.
use super::*;

impl PendingReload {
    pub(crate) fn offer_cli_archive(
        slot: &ReloadSlot,
        archive: crate::wanglib::ObservedArchive,
        notice: String,
    ) -> bool {
        let policy = ReloadPolicy::Archive(archive.package().runtime_capability_ceiling());
        Self::offer_archive_with_policy(slot, archive, Some(notice), policy)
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
}

#[cfg(all(test, target_os = "windows"))]
mod tests;

#[cfg(all(test, target_os = "windows", panic = "unwind"))]
mod stamp_tests;
