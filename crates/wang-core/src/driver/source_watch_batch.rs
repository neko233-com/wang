//! An explicitly opted-in, cooperative local filesystem watch. The marker
//! orders batches; it does not authorize another package or a runtime mode.
use std::path::{Path, PathBuf};

use crate::{
    ast::{ImportPath, Item},
    host::Host,
    loader::{self, LoadedProject},
    manifest::{
        portable_release::offline_input::{HeldWatchBatchMarker, QueuedWatchBatchMarker, WatchBatchRoot},
        Manifest, Project,
    },
    project::LocalWorkspaceRoot,
    source::{Diagnostic, Span},
    Vm,
};

const SETUP: &str = "E_SOURCE_WATCH_BATCH_SETUP";
const GRAPH: &str = "E_SOURCE_WATCH_BATCH_GRAPH";

fn refusal(code: &str, message: &str) -> Vec<Diagnostic> {
    vec![Diagnostic::error_code(None, Span::default(), code, message)]
}

#[derive(Clone, Copy)]
enum Marker { Begin(u64), Commit(u64) }

fn parse(bytes: &[u8]) -> Option<Marker> {
    let body = bytes.strip_suffix(b"\n")?;
    let (begin, digits) = if let Some(n) = body.strip_prefix(b"begin ") {
        (true, n)
    } else {
        (false, body.strip_prefix(b"commit ")?)
    };
    if digits.is_empty() || digits.len() > 20
        || (digits.len() > 1 && digits[0] == b'0')
        || !digits.iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let number: u64 = std::str::from_utf8(digits).ok()?.parse().ok()?;
    match (begin, number) {
        (true, 0) => None,
        (true, n) => Some(Marker::Begin(n)),
        (false, n) => Some(Marker::Commit(n)),
    }
}

#[derive(Debug, Eq, PartialEq)]
struct Graph {
    entry: usize,
    modules: Vec<Module>,
}

#[derive(Debug, Eq, PartialEq)]
struct Module {
    path: PathBuf,
    owner: PathBuf,
    imports: Vec<(String, Option<String>)>,
    aliases: std::collections::HashMap<String, usize>,
}

impl Graph {
    fn from_loaded(loaded: &LoadedProject, root: &Path) -> Result<Self, Vec<Diagnostic>> {
        let reject = || refusal(GRAPH, "manual watch requires the original bounded local-file graph");
        let mut modules = Vec::with_capacity(loaded.modules.len());
        for unit in &loaded.modules {
            if unit.package_root.as_path() != root || !unit.source.path.starts_with(root) {
                return Err(reject());
            }
            let mut imports = Vec::new();
            for item in &unit.ast.items {
                let Item::Import(import) = item else { continue; };
                let ImportPath::File(path) = &import.path else { return Err(reject()); };
                imports.push((path.clone(), import.alias.clone()));
            }
            modules.push(Module {
                path: unit.source.path.clone(), owner: unit.package_root.clone(),
                imports, aliases: unit.aliases.clone(),
            });
        }
        Ok(Self { entry: loaded.entry, modules })
    }
}

#[doc(hidden)]
pub struct ManualSourceWatch {
    marker_root: WatchBatchRoot,
    boundary: LocalWorkspaceRoot,
    initial_config: Vec<u8>,
    project: Project,
    original: Graph,
    highest_seen: u64,
    consumed: u64,
    waiting: Option<u64>,
}

#[doc(hidden)]
pub enum ManualSourcePoll {
    Quiet,
    Pause(Option<u64>),
    Rejected { ticket: u64, diagnostics: Vec<Diagnostic> },
    Checked(ManualSourceOffer),
}

/// Only the complete ordinary checker over this fixed package can mint this
/// feedback/path custody pair. The ordinary VM still verifies activation.
#[doc(hidden)]
pub struct ManualSourceOffer {
    marker: QueuedWatchBatchMarker,
    queue_guard: HeldWatchBatchMarker,
    ticket: u64,
    build: super::Build,
}

impl ManualSourceOffer {
    pub fn ticket(&self) -> u64 { self.ticket }

    pub(crate) fn into_parts(self) -> (QueuedWatchBatchMarker, HeldWatchBatchMarker, super::Build) {
        (self.marker, self.queue_guard, self.build)
    }
}

impl ManualSourceWatch {
    pub fn start<H: Host>(requested: &Path, vm: &mut Vm<H>) -> Result<Self, Vec<Diagnostic>> {
        let stop = || refusal(SETUP, "manual source watch requires a held committed marker and plain local package");
        let marker = HeldWatchBatchMarker::open(requested).map_err(|_| stop())?;
        let Some(Marker::Commit(initial)) = parse(marker.bytes()) else { return Err(stop()); };
        let marker_root = marker.root().map_err(|_| stop())?;
        let config = marker.configuration().map_err(|_| stop())?;
        let manifest = Manifest::parse(config.path(), std::str::from_utf8(config.bytes()).map_err(|_| stop())?)
            .map_err(|_| stop())?;
        if !manifest.dependencies.is_empty() { return Err(stop()); }
        let boundary = LocalWorkspaceRoot::open(marker_root.path()).map_err(|_| stop())?;
        if boundary.path() != marker_root.path() { return Err(stop()); }
        let entry = Path::new(&manifest.package.entry);
        if entry.components().next().is_none()
            || !entry.components().all(|component| matches!(component, std::path::Component::Normal(_)))
            || entry.extension().is_none_or(|s| s != "wang")
        {
            return Err(stop());
        }
        let project = Project { root: boundary.path().to_owned(),
            entry: boundary.path().join(entry), manifest, single_file: false };
        let loaded = loader::load_refactor_snapshot(&project, &boundary)?;
        let original = Graph::from_loaded(&loaded, boundary.path())?;
        let build = super::check_loaded(&project, None, loaded)?;
        crate::interp::check_source_watch_entry_mode(&build.program)?;
        config.recheck().map_err(|_| stop())?;
        vm.set_allowed_modules(build.allowed_modules.as_ref());
        vm.load(build.program, false)?;
        // marker and config deny changes through completion of the initial load.
        Ok(Self { marker_root, boundary, initial_config: config.bytes().to_vec(), project,
            original, highest_seen: initial, consumed: initial, waiting: None })
    }

    pub fn observe(&mut self) -> ManualSourcePoll {
        let Ok(marker) = self.marker_root.read_marker() else { return self.pause(); };
        match parse(marker.bytes()) {
            Some(Marker::Begin(ticket)) if ticket >= self.highest_seen && ticket > self.consumed => {
                self.highest_seen = ticket;
                if self.waiting.replace(ticket) == Some(ticket) { ManualSourcePoll::Quiet }
                else { ManualSourcePoll::Pause(Some(ticket)) }
            }
            Some(Marker::Commit(ticket)) if ticket >= self.highest_seen && ticket > self.consumed => {
                self.highest_seen = ticket;
                self.consumed = ticket; // success or failure consumes the trigger once
                self.waiting = None;
                match self.check(ticket, marker) {
                    Ok(offer) => ManualSourcePoll::Checked(offer),
                    Err(diagnostics) => ManualSourcePoll::Rejected { ticket, diagnostics },
                }
            }
            Some(Marker::Commit(ticket)) if ticket == self.consumed && ticket == self.highest_seen => {
                ManualSourcePoll::Quiet
            }
            _ => self.pause(),
        }
    }

    fn pause(&mut self) -> ManualSourcePoll {
        self.waiting = None;
        ManualSourcePoll::Pause(None)
    }

    fn check(&self, ticket: u64, marker: HeldWatchBatchMarker) -> Result<ManualSourceOffer, Vec<Diagnostic>> {
        let invalid = || refusal(SETUP, "manual source watch requires the original manifest and no lock");
        let config = marker.configuration().map_err(|_| invalid())?;
        if config.bytes() != self.initial_config.as_slice() { return Err(invalid()); }
        // This existing loader has bounded, in-root no-package reads before
        // checking. An edited in-root import can be parsed but no changed graph
        // can become a candidate. No outside import is opened.
        let loaded = loader::load_refactor_snapshot(&self.project, &self.boundary)?;
        if Graph::from_loaded(&loaded, self.boundary.path())? != self.original {
            return Err(refusal(GRAPH, "manual source watch does not change the initial local-file graph"));
        }
        let build = super::check_loaded(&self.project, None, loaded)?;
        crate::interp::check_source_watch_entry_mode(&build.program)?;
        config.recheck().map_err(|_| invalid())?;
        let pin = marker.pin_for_queue().map_err(|_| invalid())?;
        Ok(ManualSourceOffer { marker: pin, queue_guard: marker, ticket, build })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::{SystemTime, UNIX_EPOCH}};
    use crate::BufferHost;

    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            for leaf in ["main.wang", "wang.toml", "wang.watch-batch", "batch.pending"] {
                let _ = fs::remove_file(self.0.join(leaf));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn held_queued_batch_refuses_replaced_marker_before_any_vm_poll() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("wang-batch-custody-{}-{nonce}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let fixture = Fixture(root);
        let manifest = fixture.0.join("wang.toml");
        let main = fixture.0.join("main.wang");
        let marker = fixture.0.join("wang.watch-batch");
        let staging = fixture.0.join("batch.pending");
        let mark = |text: &[u8]| {
            fs::write(&staging, text).unwrap();
            fs::rename(&staging, &marker).expect("ordinary same-directory marker replacement");
        };
        fs::write(&manifest, "[package]\nname = 'batch-fence'\nentry = 'main.wang'\n").unwrap();
        fs::write(&main, "hot var score: int64 = 11; fn main() { Io.Println(\"A:{score}\"); }").unwrap();
        fs::write(&marker, b"commit 0\n").unwrap();
        let mut vm = Vm::new(BufferHost::new());
        let mut watch = ManualSourceWatch::start(&fixture.0, &mut vm).unwrap();
        let slot = vm.reload_slot();

        mark(b"begin 1\n");
        fs::write(&main, "hot var score: int64 = 90; fn main() { Io.Println(\"D:{score}\"); }").unwrap();
        mark(b"commit 1\n");
        let ManualSourcePoll::Checked(offer) = watch.observe() else { panic!("expected one checked offer"); };
        assert_eq!(offer.ticket(), 1);
        assert!(Vm::<BufferHost>::publish_manual_source_reload(&slot, offer, None));
        assert!(slot.lock().unwrap().is_some());

        // Replace the real delete-shared inode with a new inode containing
        // identical bytes. Neither the checker nor the VM polls between
        // enqueue and replacement; only the VM may consume the old offer.
        mark(b"commit 1\n");
        assert!(slot.lock().unwrap().is_some());
        assert_eq!(vm.run().unwrap(), 0);
        assert!(slot.lock().unwrap().is_none());
        assert_eq!(vm.reload_count, 0);
        assert_eq!(vm.host().take_out(), "A:11\n");
        assert_eq!(vm.host().take_err(), "");
        assert!(matches!(watch.observe(), ManualSourcePoll::Quiet));
    }
}
