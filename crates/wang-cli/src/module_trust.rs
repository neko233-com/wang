use clap::{Args, Subcommand};
use std::{io::{self, IsTerminal, Write}, path::{Path, PathBuf}};
use wang_core::manifest::{
    approve_module_from_attached_console, export_local_module_bundle, export_local_range_bundle,
    import_local_module, ModuleRangeExport, ModuleSourceExport,
    setup_module_policy_from_attached_console, verify_local_module_bundle,
    ModuleImportError, ModuleImportOutcome, ModuleSetupError, ModuleTrustError, ModuleTrustOutcome, ModuleVerifyError,
};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Create the absent private account policy directory from the attached Windows console.
    Setup,
    /// Verify and preseed one previously approved local offline bundle without enabling it.
    Import(Import),
    /// Write one checked ordinary source WANGTR01 bundle to non-terminal stdout.
    Export(Export),
    /// Write one checked planning-only WANGTR01 frame to non-terminal stdout.
    ExportRange(ExportRange),
    /// Verify one ordinary local bundle's bytes against an expected content ID; does not confer trust.
    Verify(Verify),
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
        Command::Verify(request) => verify(request),
        Command::Export(request) => write_export(&request.root, "module", export_local_module_bundle,
            ModuleSourceExport::bytes, ModuleSourceExport::content_id),
        Command::ExportRange(request) => write_export(&request.root, "range", export_local_range_bundle,
            ModuleRangeExport::bytes, ModuleRangeExport::content_id),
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
pub(crate) struct Export {
    /// Explicit ordinary local module directory with a wang.toml and a single source entry.
    root: PathBuf,
}

#[derive(Args)]
pub(crate) struct ExportRange {
    /// Explicit local leaf with package.metadata.wang_resolve v1 in its wang.toml.
    root: PathBuf,
}

#[derive(Args)]
pub(crate) struct Verify {
    /// Absolute plain local ordinary WANGTR01 bundle filename.
    bundle: PathBuf,
    /// Expected canonical lowercase content ID, obtained separately.
    #[arg(long)]
    content_id: String,
}

fn verify(request: Verify) -> i32 {
    let verified = match verify_local_module_bundle(&request.bundle, &request.content_id) {
        Ok(id) => id,
        Err(error) => {
            let message = match error {
                ModuleVerifyError::ExpectedId => "Expected a canonical lowercase content ID.",
                ModuleVerifyError::Bundle => "The exact ordinary local WANGTR01 file or its framing was refused.",
                ModuleVerifyError::ContentId => "The canonical index does not match the expected content ID.",
                ModuleVerifyError::Payload => "The actual module bytes do not match the canonical index.",
                ModuleVerifyError::Role => "Expected an ordinary two-member module bundle; planning frames are not admitted.",
            };
            eprintln!("[wang] E_STORE_BUNDLE_VERIFY: {message}");
            return 1;
        }
    };
    let mut stdout = io::stdout().lock();
    if writeln!(stdout, "verified {verified}").and_then(|()| stdout.flush()).is_err() {
        eprintln!("[wang] E_STORE_BUNDLE_OUTPUT: could not write the verification result.");
        return 1;
    }
    0
}

fn write_export<T>(
    root: &Path, kind: &str,
    prepare: impl FnOnce(&Path) -> Result<T, Vec<wang_core::source::Diagnostic>>,
    bytes: fn(&T) -> &[u8],
    content_id: fn(&T) -> String,
) -> i32 {
    let stdout = io::stdout();
    if stdout.is_terminal() {
        eprintln!("[wang] E_STORE_BUNDLE_OUTPUT: redirect binary WANGTR01 stdout to a file or pipe.");
        return 1;
    }
    let frame = match prepare(root) {
        Ok(frame) => frame,
        Err(diagnostics) => {
            eprintln!("{}", wang_core::source::render_diagnostics(&diagnostics));
            return 1;
        }
    };
    let mut stdout = stdout.lock();
    if stdout.write_all(bytes(&frame)).and_then(|()| stdout.flush()).is_err() {
        eprintln!("[wang] E_STORE_BUNDLE_OUTPUT: could not write the complete {kind} frame.");
        return 1;
    }
    // Content-only identity: no origin approval, install or project binding.
    let _ = writeln!(io::stderr().lock(), "[wang] {kind}-frame content_id={}", content_id(&frame));
    0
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
