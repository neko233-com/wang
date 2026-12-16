use super::*;

impl<H: Host> Vm<H> {
    /// Public C host cold initialization retains its ordinary phase and status
    /// behavior. Only the checked module policy is newly installed with it.
    #[doc(hidden)]
    pub fn load_hosted_archive(
        &mut self,
        checked: crate::wanglib::HostedArchive,
    ) -> Result<(), Vec<Diagnostic>> {
        let package = checked.0;
        let policy = ReloadPolicy::HostedArchive(package.runtime_capability_ceiling());
        self.load_with_policy(package.program, false, policy)
    }

    /// Keep the C host's existing single mailbox and watcher behavior while
    /// retaining the verified policy through the VM's own safe point.
    #[doc(hidden)]
    pub fn publish_hosted_archive(slot: &ReloadSlot, checked: crate::wanglib::HostedArchive) {
        let package = checked.0;
        let policy = ReloadPolicy::HostedArchive(package.runtime_capability_ceiling());
        Self::publish_candidate(slot, PendingReload {
            program: package.program, policy, commit_notice: None, archive_image: None,
        });
    }
}
