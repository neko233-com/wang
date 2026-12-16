use super::*;

impl<H: Host> Vm<H> {
    /// Public C host cold initialization retains its ordinary phase and status
    /// behavior. Only the checked module policy is newly installed with it.
    #[doc(hidden)]
    pub fn load_hosted_archive(
        &mut self,
        checked: crate::wanglib::HostedArchive,
    ) -> Result<(), Vec<Diagnostic>> {
        let policy = ReloadPolicy::HostedArchive(checked.package().runtime_capability_ceiling());
        let (program, image) = checked.0.into_program();
        self.load_with_image(program, false, policy, Some(image))
    }

    /// Keep the C host's existing single mailbox and watcher behavior while
    /// retaining the verified policy through the VM's own safe point.
    #[doc(hidden)]
    pub fn publish_hosted_archive(slot: &ReloadSlot, checked: crate::wanglib::HostedArchive) {
        PendingReload::offer_hosted_archive(slot, checked);
    }
}

impl PendingReload {
    pub(crate) fn offer_hosted_archive(
        slot: &ReloadSlot,
        checked: crate::wanglib::HostedArchive,
    ) -> bool {
        let policy = ReloadPolicy::HostedArchive(checked.package().runtime_capability_ceiling());
        Self::offer_archive_with_policy(slot, checked.0, None, policy)
    }

    pub(crate) fn withdraw_hosted_archive_offer(slot: &ReloadSlot, rejected: [u8; 32]) {
        let obsolete = slot.lock().ok().and_then(|mut pending| {
            let candidate = pending.as_ref()?;
            if matches!(&candidate.policy, ReloadPolicy::HostedArchive(_))
                && candidate.archive_image.is_some_and(|image| image != rejected)
            {
                pending.take()
            } else {
                None
            }
        });
        // Destroy only an unconsumed ordinary host offer, outside the lock.
        drop(obsolete);
    }
}
