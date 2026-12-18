//! The optional manual watcher uses the same ordinary VM and safe point.
use std::path::Path;

#[cfg(not(all(windows, target_arch = "x86_64", target_env = "msvc")))]
pub(super) fn run(_: &Path, _: Vec<String>, _: &str) -> Result<(), String> {
    Err("--watch-batch requires Windows x64 MSVC local source watch".into())
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(super) fn run(path: &Path, args: Vec<String>, error_format: &str) -> Result<(), String> {
    use std::{sync::mpsc, thread, time::Duration};
    use wang_core::{driver::{ManualSourcePoll, ManualSourceWatch}, host::StdHost,
        interp::SourceWatchAttempt, Vm};

    if path.extension().is_some_and(|s| s == "wanglib") {
        return Err("--watch-batch is only for an explicit ordinary source package".into());
    }
    let mut vm = Vm::new(StdHost::with_args(args));
    let mut watcher = ManualSourceWatch::start(path, &mut vm).map_err(|diags| {
        super::emit_diagnostics(&diags, error_format);
        "manual source watch could not start".to_string()
    })?;
    let slot = vm.reload_slot();
    let feedback = error_format == "json";
    let (stop, wake) = mpsc::sync_channel::<()>(0);
    let worker = thread::Builder::new().name("wang-manual-watch".into()).spawn(move || {
        let mut next = feedback.then(SourceWatchAttempt::first);
        while let Err(mpsc::RecvTimeoutError::Timeout) = wake.recv_timeout(Duration::from_millis(200)) {
            match watcher.observe() {
                ManualSourcePoll::Quiet => {}
                ManualSourcePoll::Pause(ticket) => {
                    super::withdraw_unconsumed_source_offer(&slot);
                    if let Some(ticket) = ticket {
                        if feedback { eprint!("{}", SourceWatchAttempt::waiting(ticket)); }
                        else { eprintln!("[wang] batch {ticket} open; waiting for commit"); }
                    }
                }
                ManualSourcePoll::Rejected { ticket, diagnostics } => {
                    super::withdraw_unconsumed_source_offer(&slot);
                    let attempt = next.map(|attempt| attempt.with_batch(ticket));
                    next = next.and_then(SourceWatchAttempt::next);
                    if let Some(attempt) = attempt { eprint!("{}", attempt.rejected_check(&diagnostics)); }
                    if !feedback { super::print_diagnostics(&diagnostics); }
                }
                ManualSourcePoll::Checked(offer) => {
                    let ticket = offer.ticket();
                    let attempt = next.map(|attempt| attempt.with_batch(ticket));
                    next = next.and_then(SourceWatchAttempt::next);
                    if Vm::<StdHost>::publish_manual_source_reload(&slot, offer, attempt) {
                        if let Some(attempt) = attempt { eprint!("{}", attempt.queued()); }
                        if !feedback { eprintln!("[wang] batch {ticket} queued; awaiting VM safe point"); }
                    }
                }
            }
        }
    }).map_err(|_| "cannot start manual source watcher".to_string())?;
    let result = vm.run();
    drop(stop);
    worker.join().map_err(|_| "manual source watcher did not finish".to_string())?;
    super::finish_vm_result(result, true)
}
