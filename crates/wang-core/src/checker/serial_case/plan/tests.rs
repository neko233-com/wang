use super::*;
use std::fs;

mod sidecar;

// Only disposable source/config inputs. Neither check can create an image,
// a runnable project, a VM invocation or a live task.
struct Local(PathBuf);

impl Local {
    fn new(label: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "wang-case-plan-{}-{}-{}",
            std::process::id(),
            label,
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .unwrap().as_nanos(),
        ));
        fs::create_dir(&root).unwrap();
        let local = Self(root);
        fs::write(local.0.join("wang.toml"), "[package]\nname = 'serial'\n").unwrap();
        fs::write(local.file(), example()).unwrap();
        local
    }

    fn file(&self) -> PathBuf {
        self.0.join("cases.test.wang")
    }
}

impl Drop for Local {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.file());
        let _ = fs::remove_file(self.0.join("wang.toml"));
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
#[ignore = "private, non-executable plan; requires WANG_P01_TYPED_ASYNC=1"]
fn serial_case_plan_binds_file_selection_layout_and_borrow() {
    let local = Local::new("closed");
    let p = plan_serial_cases(&local.file(), None, CASES).unwrap();
    assert_eq!(p.ordered.len(), 2);
    assert_eq!(p.owner, 1);
    assert_eq!(p.ordered[p.owner].key, "m0::observe");
    assert_eq!(p.cuts[0].resume, 4..9);
    assert_eq!(p.cuts[1].resume, 10..13);
    assert_eq!((p.edge.carry_mask, p.edge.kill_mask, p.edge.birth_mask), (1, 6, 6));
    assert_eq!(p.cuts[0].live[1].1.ty, Type::Bool);
    assert_eq!(p.cuts[1].live[1].1.ty, I32);
    assert_eq!(p.references.len(), 3);
    assert!(p.references.contains(&(p.root.start, p.root.worker.clone())));
    for cut in &p.cuts {
        assert!(p.references.contains(&(cut.ids[0], cut.target.clone())));
        assert!(p.scalar_types.contains(&(cut.leaf_return, I32)));
    }
    assert_eq!(p.borrow.formal, "out");
    let sends: Vec<_> = p.borrow.sends.iter().map(|s| s.pc.number()).collect();
    assert_eq!(sends, [1, 2, 2]); // lexical sites, not a claim that all ran

    // Same keys and local IDs, but new checked bytes cannot reuse a snapshot.
    fs::write(local.file(), example().replace("measure(4, reports)", "measure(5, reports)")).unwrap();
    let changed = plan_serial_cases(&local.file(), None, CASES).unwrap();
    assert_eq!(p.references, changed.references);
    assert_eq!(changed.root.seed.1, 5);
    assert_ne!(p.origin, changed.origin);
}

#[test]
#[ignore = "private, non-executable plan; requires WANG_P01_TYPED_ASYNC=1"]
fn serial_case_plan_rejects_selection_drift_and_respects_module_policy() {
    let local = Local::new("boundary");
    let reversed = [CASES[1], CASES[0]];
    for selected in [&CASES[1..], &reversed[..]] {
        let errors = plan_serial_cases(&local.file(), None, selected).unwrap_err();
        assert_eq!(errors[0].code.as_deref(), Some(CODE));
    }
    let ordinary = crate::loader::load(&Project::discover(&local.file()).unwrap(), None).unwrap();
    let errors = check(ordinary.modules, ordinary.entry, None).unwrap_err();
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_ASYNC_UNPROVEN")));

    fs::write(local.0.join("wang.toml"),
        "[package]\nname = 'serial'\n[modules]\nallow = ['Channel']\n").unwrap();
    let errors = plan_serial_cases(&local.file(), None, CASES).unwrap_err();
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_ASYNC_UNPROVEN")));
}
