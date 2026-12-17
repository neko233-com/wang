use clap::{Args, Subcommand};
use std::{io::{self, IsTerminal, Write}, path::{Path, PathBuf}};
use wang_core::manifest::{
    approve_module_from_attached_console, export_local_range_bundle, import_local_module, plan_local_module_enable,
    setup_module_policy_from_attached_console, ModuleEnablePlan, ModuleEnablePlanError,
    ModuleImportError, ModuleImportOutcome, ModuleSetupError, ModuleTrustError, ModuleTrustOutcome,
};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Create the absent private account policy directory from the attached Windows console.
    Setup,
    /// Verify and preseed one previously approved local offline bundle without enabling it.
    Import(Import),
    /// Write one checked planning-only WANGTR01 frame to non-terminal stdout.
    ExportRange(ExportRange),
    /// Check one already imported module and preview its portable lock; writes and enables nothing.
    PlanEnable(PlanEnable),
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
        Command::Import(request) => import(request),
        Command::ExportRange(request) => export_range(&request.root),
        Command::PlanEnable(request) => plan_enable(request),
        Command::Setup => match setup_module_policy_from_attached_console() {
            Ok(()) => {
                println!("Private account policy directory created. No release approved, imported or enabled.");
                0
            }
            Err(error) => {
                let message = match error {
                    ModuleSetupError::Confirmation(ModuleTrustError::AttachedConsoleRequired) =>
                        "An attached Windows console is required; redirected and detached input are refused.",
                    ModuleSetupError::Confirmation(ModuleTrustError::Cancelled) => "Setup cancelled.",
                    ModuleSetupError::Confirmation(_) => "Setup confirmation was refused.",
                    ModuleSetupError::UnsupportedHost =>
                        "This Windows host does not support safe automatic policy setup. An independently provisioned, verified policy can still be used.",
                    ModuleSetupError::ExistingUnchanged =>
                        "The fixed policy directory name already exists. Setup did not use or modify it.",
                    ModuleSetupError::AccountPolicyRefused =>
                        "The protected parent could not be verified or Windows refused setup.",
                    ModuleSetupError::Unconfirmed =>
                        "Policy setup could not be confirmed. No automatic retry or cleanup was attempted.",
                };
                eprintln!("[wang] {message}");
                1
            }
        },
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

#[derive(Args)]
pub(crate) struct Import {
    /// Absolute plain local WANGTR01 bundle filename.
    bundle: PathBuf,
    /// Exact canonical HTTPS release origin; no network is contacted.
    #[arg(long)]
    origin: String,
    /// Exact portable package subdirectory; omitted means repository root.
    #[arg(long, default_value = "")]
    subdir: String,
    #[arg(long)]
    module: String,
    #[arg(long)]
    version: String,
    /// Exact raw tag object (or commit for a lightweight tag).
    #[arg(long)]
    raw_tag: String,
    /// Exact peeled commit.
    #[arg(long)]
    commit: String,
}

#[derive(Args)]
pub(crate) struct ExportRange {
    /// Explicit local leaf with package.metadata.wang_resolve v1 in its wang.toml.
    root: PathBuf,
}

fn export_range(root: &Path) -> i32 {
    let stdout = io::stdout();
    if stdout.is_terminal() {
        eprintln!("[wang] E_STORE_BUNDLE_OUTPUT: redirect binary WANGTR01 stdout to a file or pipe.");
        return 1;
    }
    let frame = match export_local_range_bundle(root) {
        Ok(frame) => frame,
        Err(diagnostics) => {
            eprintln!("{}", wang_core::source::render_diagnostics(&diagnostics));
            return 1;
        }
    };
    let mut stdout = stdout.lock();
    if stdout.write_all(frame.bytes()).and_then(|()| stdout.flush()).is_err() {
        eprintln!("[wang] E_STORE_BUNDLE_OUTPUT: could not write the complete range frame.");
        return 1;
    }
    // Content-only identity: no origin approval, install or project binding.
    let _ = writeln!(io::stderr().lock(), "[wang] range-frame content_id={}", frame.content_id());
    0
}

#[derive(Args)]
pub(crate) struct PlanEnable {
    /// Explicit local project directory with one matching already declared alias and no wang.lock.
    project: PathBuf,
    #[arg(long)]
    alias: String,
    #[arg(long)]
    profile: Option<String>,
    #[arg(long)]
    origin: String,
    #[arg(long, default_value = "")]
    subdir: String,
    #[arg(long)]
    module: String,
    #[arg(long)]
    version: String,
    #[arg(long)]
    raw_tag: String,
    #[arg(long)]
    commit: String,
    /// Exact lowercase SHA-256 of the already imported tree.
    #[arg(long)]
    content_id: String,
    /// Independently obtained exact approved release transcript SHA-256.
    #[arg(long)]
    release_sha256: String,
}

impl PlanEnable {
    fn request(&self) -> ModuleEnablePlan<'_> {
        ModuleEnablePlan { project: &self.project, alias: &self.alias, profile: self.profile.as_deref(),
            origin: &self.origin, subdir: &self.subdir, module: &self.module, version: &self.version,
            raw_tag: &self.raw_tag, commit: &self.commit, content_id: &self.content_id,
            release_sha256: &self.release_sha256 }
    }
}

fn plan_enable(request: PlanEnable) -> i32 {
    match plan_local_module_enable(request.request(), |lock| {
        let record = serde_json::json!({
            "format": "wang-offline-module-enable-plan/1",
            "checked": true, "activated": false, "writes": false,
            "lock": { "path": "wang.lock", "version": 5, "toml": lock },
        });
        let mut stdout = io::stdout().lock();
        serde_json::to_writer(&mut stdout, &record).map_err(io::Error::other)?;
        stdout.write_all(b"\n")?;
        stdout.flush()
    }) {
        Ok(()) => 0,
        Err(ModuleEnablePlanError::Project(diagnostics)) => {
            eprintln!("{}", wang_core::source::render_diagnostics(&diagnostics));
            1
        }
        Err(error) => {
            let message = match error {
                ModuleEnablePlanError::Claims => "E_STORE_MODULE_CLAIMS: exact release coordinates and transcript disagree",
                ModuleEnablePlanError::Approval => "E_STORE_MODULE_APPROVAL: no matching verified account approval",
                ModuleEnablePlanError::Store => "E_STORE_MODULE_CONTENT: existing private store or exact imported tree unavailable",
                ModuleEnablePlanError::Output => "E_STORE_MODULE_OUTPUT: cannot write lock preview to stdout",
                ModuleEnablePlanError::Project(_) => unreachable!(),
            };
            eprintln!("[wang] {message}; nothing enabled.");
            1
        }
    }
}

#[cfg(test)]
mod plan_tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct TestCli {
        #[command(subcommand)]
        command: Command,
    }

    #[test]
    fn enable_preview_requires_exact_transcript_before_opening_any_path() {
        let raw_tag = "1".repeat(40);
        let commit = "2".repeat(40);
        let content = "3".repeat(64);
        let bad_release = "4".repeat(64);
        let argv = ["module", "plan-enable", "not-opened", "--alias", "example",
            "--origin", "https://example.org/studio/mods", "--subdir", "libs/example",
            "--module", "example", "--version", "1.2.3", "--raw-tag", &raw_tag,
            "--commit", &commit, "--content-id", &content, "--release-sha256", &bad_release];
        assert!(TestCli::try_parse_from(argv[..argv.len() - 2].iter().copied()).is_err());
        let parsed = TestCli::try_parse_from(argv).unwrap();
        let Command::PlanEnable(plan) = parsed.command else { panic!("expected plan-enable") };
        assert!(matches!(plan_local_module_enable(plan.request(), |_| panic!("no preview may escape")),
            Err(ModuleEnablePlanError::Claims)));
    }
}

fn import(request: Import) -> i32 {
    match import_local_module(&request.bundle, &request.origin, &request.subdir,
        &request.module, &request.version, &request.raw_tag, &request.commit)
    {
        Ok(ModuleImportOutcome::Reused { content_id }) => {
            println!("Reused verified module content {content_id}. Nothing enabled.");
            0
        }
        Ok(ModuleImportOutcome::VerifiedUnderLease { content_id }) => {
            println!("Verified module content {content_id} in the local store. Nothing enabled.");
            0
        }
        Ok(ModuleImportOutcome::Busy) => {
            eprintln!("[wang] Module store is busy for this content; no payload was read.");
            1
        }
        Err(error) => {
            let message = match error {
                ModuleImportError::Claims => "The explicit release identity is invalid.",
                ModuleImportError::Bundle => "The exact local module bundle could not be admitted.",
                ModuleImportError::Approval => "The exact release has no matching verified account approval.",
                ModuleImportError::Store => "The private store or exact content publication could not be verified.",
            };
            eprintln!("[wang] {message} Nothing enabled.");
            1
        }
    }
}
