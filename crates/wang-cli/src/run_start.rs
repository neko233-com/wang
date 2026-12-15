//! The watch baseline is evidence about inputs, not an owner of executable code.
use std::path::PathBuf;
use wang_core::driver::{Build, SourceWatchSession, SourceWatchSnapshot};
use wang_core::{Diagnostic, Host, Vm};

pub(super) struct Watch {
    pub(super) session: SourceWatchSession,
    pub(super) checked_watch_paths: Vec<PathBuf>,
    pub(super) last_snapshot: SourceWatchSnapshot,
    pub(super) file_count: usize,
}

pub(super) fn load_source<H: Host>(
    vm: &mut Vm<H>,
    build: Build,
    session: Option<SourceWatchSession>,
) -> Result<Option<Watch>, Vec<Diagnostic>> {
    let watch = if let Some(session) = session {
        let last_snapshot = session.snapshot_for_build(&build, None);
        Some(Watch {
            session,
            checked_watch_paths: build.watch_paths,
            last_snapshot,
            file_count: build.files.len(),
        })
    } else {
        None
    };
    vm.set_allowed_modules(build.allowed_modules.as_ref());
    vm.load(build.program, false)?;
    Ok(watch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Arc;
    use wang_core::BufferHost;

    struct Project(PathBuf);

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0.join("main.wang"));
            let _ = fs::remove_file(self.0.join("wang.toml"));
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn source_watch_startup_releases_the_first_program_only_after_replacement() {
        let dir = std::env::temp_dir().join(format!("wang-watch-owner-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let project = Project(dir);
        let source = project.0.join("main.wang");
        fs::write(
            project.0.join("wang.toml"),
            "[package]\nname='owner'\nentry='main.wang'\n[modules]\nallow=['Io']\n",
        ).unwrap();
        fs::write(&source, "hot var n: int = 10; fn main() { n += 1; Io.Println(n); }").unwrap();
        let mut session = SourceWatchSession::default();
        let initial = session.build_path(&project.0, None).unwrap();
        let first = Arc::downgrade(&initial.program);
        let mut vm = Vm::new(BufferHost::new());
        let mut watch = load_source(&mut vm, initial, Some(session)).unwrap().unwrap();
        let slot = vm.reload_slot();
        assert_eq!(watch.last_snapshot, watch.last_snapshot.recapture());
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), "11\n");

        // A valid hosted library is not a replacement for the running entry.
        fs::write(&source, "pub fn read() -> int { return 5; }").unwrap();
        assert_ne!(watch.last_snapshot, watch.last_snapshot.recapture());
        let library = watch.session.build_path(&project.0, None).unwrap();
        let rejected = Arc::downgrade(&library.program);
        Vm::<BufferHost>::publish_source_reload(&slot, library.program, library.allowed_modules);
        assert_eq!(vm.run().unwrap(), 0);
        assert!(vm.host().take_err().contains("E_HOT_RELOAD_ENTRY"));
        assert_eq!(vm.host().take_out(), "12\n");
        assert_eq!(vm.reload_count, 0);
        assert!(rejected.upgrade().is_none());
        assert!(Arc::ptr_eq(vm.project().unwrap(), &first.upgrade().unwrap()));

        fs::write(&source, "hot var n: int = 99; fn main() { n += 10; Io.Println(n); }").unwrap();
        let next = watch.session.build_path(&project.0, None).unwrap();
        let live = Arc::downgrade(&next.program);
        Vm::<BufferHost>::publish_source_reload(&slot, next.program, next.allowed_modules);
        assert!(first.upgrade().is_some());
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), "22\n");
        assert_eq!(vm.host().take_err(), "");
        assert_eq!(vm.reload_count, 1);
        assert!(first.upgrade().is_none());
        assert!(Arc::ptr_eq(vm.project().unwrap(), &live.upgrade().unwrap()));
        drop(vm);
        assert!(live.upgrade().is_none());
        // Keep the launcher's metadata, observer and reload slot alive throughout.
        assert!(!watch.checked_watch_paths.is_empty());
        assert!(slot.lock().unwrap().is_none());
    }
}
