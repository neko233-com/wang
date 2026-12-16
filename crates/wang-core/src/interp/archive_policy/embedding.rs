use super::*;

impl<H: Host> Vm<H> {
    /// Install only a packet produced by the actual Embed archive checker.
    /// Reuse the VM's staged program/policy rollback, not the stock owned
    /// archive executor or scheduler admission.
    #[doc(hidden)]
    pub fn load_checked_embed_archive(
        &mut self,
        checked: crate::wanglib::CheckedEmbedArchive,
        preserve_hot: bool,
    ) -> Result<(), LoadFailure> {
        let policy = if checked.retain_policy {
            ReloadPolicy::EmbedArchive(checked.package.runtime_capability_ceiling())
        } else {
            ReloadPolicy::Keep
        };
        self.load_staged(
            checked.package.program, preserve_hot, policy,
            PublicationPhase::ColdInitialization, None,
        )
    }
}
