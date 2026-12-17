use clap::Subcommand;
use wang_core::manifest::{approve_module_from_attached_console, ModuleTrustError, ModuleTrustOutcome};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Explicit account-local offline release trust.
    Trust {
        #[command(subcommand)]
        command: Trust,
    },
}

#[derive(Subcommand)]
pub(crate) enum Trust {
    /// Approve one exact release from the attached Windows console.
    Approve,
}

pub(crate) fn run(command: Command) -> i32 {
    match command {
        Command::Trust { command: Trust::Approve } => match approve_module_from_attached_console() {
            Ok(ModuleTrustOutcome::Recorded) => {
                println!("Exact release approved for this Windows account. Nothing imported or enabled.");
                0
            }
            Ok(ModuleTrustOutcome::AlreadyExact) => {
                println!("This exact release was already approved. Nothing imported or enabled.");
                0
            }
            Err(error) => {
                let message = match error {
                    ModuleTrustError::AttachedConsoleRequired => "An attached Windows console is required; redirected and detached input are refused.",
                    ModuleTrustError::Cancelled => "Approval cancelled.",
                    ModuleTrustError::InputRefused => "The exact release identity or confirmation was refused.",
                    ModuleTrustError::AccountPolicyRefused => "The protected account policy could not be verified or the approval was refused.",
                    ModuleTrustError::ConflictingApproval => "A different fingerprint already owns this exact release route. The existing approval was not replaced.",
                    ModuleTrustError::Unconfirmed => "The approval outcome could not be confirmed. No automatic retry was attempted.",
                };
                eprintln!("[wang] {message}");
                1
            }
        },
    }
}
