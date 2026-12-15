//! Object-only assertions. No C runtime, linker, filesystem or native
//! execution; in particular a timer duration is never a race oracle here.
use super::*;
use crate::tests::in_memory_build;
use object::{Object, ObjectSection, ObjectSymbol, RelocationTarget};

const PROGRAM: &str = r#"
    async fn report(event: Task) {
        let ok = await event.Join();
        if (ok) { Io.Println(42); } else { Panic("observer"); }
    }
    fn main() {
        let interval: int32 = 23;
        let target = Task.AfterMs(interval);
        Task.LaunchResumable(report, target);
        let applied = target.Cancel();
    }
"#;

fn record<'a>(bytes: &'a [u8]) -> &'a [u8] {
    let obj = object::File::parse(bytes).unwrap();
    let image = obj.symbols().find(|s| s.name().ok() == Some(IMAGE)).unwrap();
    let section = obj.section_by_index(image.section_index().unwrap()).unwrap();
    let at = image.address() - section.address();
    let mut targets = Vec::new();
    for (offset, reloc) in section.relocations() {
        if !(at..at+80).contains(&offset) { continue; }
        let RelocationTarget::Symbol(index) = reloc.target() else { panic!("missing code symbol") };
        let target = obj.symbol_by_index(index).unwrap();
        assert_eq!(reloc.size(), 64);
        assert!(!target.is_global());
        targets.push((offset-at, target.name().unwrap()));
    }
    targets.sort_unstable();
    assert_eq!(targets, [(0, BODY), (8, RESUME)]);
    section.data_range(image.address(), 80).unwrap().unwrap()
}

fn imports(bytes: &[u8]) -> HashSet<&str> {
    object::File::parse(bytes).unwrap().symbols()
        .filter(|s| s.is_undefined()).map(|s| s.name().unwrap()).collect()
}

#[test]
fn fs_root_image_binds_roles_and_consumes_pc1_without_an_ordinary_entry() {
    let build = in_memory_build(PROGRAM);
    let selected = Selected::prepare(&build).unwrap();
    let p = &selected.proof;
    let (cancel, receiver) = p.cancel.unwrap();
    let expected = [
        1, 60, 1, 1, 0, p.timer, p.delay, p.launch, p.function, p.capture,
        p.wait, p.join, p.target, cancel, receiver, 0,
    ];
    let bytes = selected.emit().unwrap().bytes;
    let image = record(&bytes);
    assert_eq!(&image[..16], &[0; 16]);
    let words: Vec<_> = image[16..].chunks_exact(4)
        .map(|word| u32::from_le_bytes(word.try_into().unwrap())).collect();
    assert_eq!(words, expected);
    let symbols = imports(&bytes);
    for name in [
        "wang_fs_root_run_v1", "wang_fs_root_after_v1", "wang_fs_root_observe_v1",
        "wang_fs_root_cancel_v1", "wang_fs_root_worker_stop_v1",
        "wang_fs_root_worker_fault_v1", "wang_println_int",
    ] {
        assert!(symbols.contains(name), "missing {name}");
    }
    assert!(!symbols.contains("wang_fs_root_body_fault_v1"));
    assert!(!symbols.iter().any(|n| n.starts_with("wang_task_") || *n == "wang_fail"));
}

#[test]
fn fs_root_image_explicit_abort_binds_one_diagnostic_after_observe() {
    let source = PROGRAM.replace("let interval: int32 = 23;", "")
        .replace("AfterMs(interval)", "AfterMs(30000)")
        .replace("let applied = target.Cancel();", "Panic(\"root interrupted\");");
    let overlapping = in_memory_build(&source);
    assert!(Selected::prepare(&overlapping).is_err());
    let build = in_memory_build(&source.replace("Panic(\"observer\")", "Io.Println(43)"));
    let selected = Selected::prepare(&build).unwrap();
    assert!(matches!(selected.proof.end, RootEnd::Abort { .. }));
    let generated = selected.emit().unwrap();
    assert!(generated.abort && !generated.cancel);
    let bytes = &generated.bytes;
    assert_eq!(&record(bytes)[24..28], &[0; 4]);
    let symbols = imports(bytes);
    assert!(symbols.contains("wang_fs_root_body_fault_v1"));
    assert!(!symbols.contains("wang_fail") && !symbols.contains("wang_fs_root_cancel_v1"));
    assert!(!symbols.contains("wang_fs_root_worker_fault_v1"));
}

#[test]
fn fs_root_image_does_not_adopt_every_compatibility_plan() {
    for source in [
        PROGRAM.replace("int32 = 23;", "int32 = 21 + 2;"),
        PROGRAM.replace("Task.LaunchResumable(", "let receipt = Task.LaunchResumable("),
        PROGRAM.replace("Io.Println(42);", "Io.Println(42); Io.Println(43);"),
    ] {
        let build = in_memory_build(&source);
        let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        assert!(compiler.root_plan.is_some());
        assert!(Selected::prepare(&build).is_err());
    }
}

#[test]
fn fs_root_image_refuses_unproved_or_mixed_roles_before_codegen() {
    let other = in_memory_build(&PROGRAM.replace("let applied = target.Cancel();", "Io.Println(1);"));
    assert!(matches!(Selected::prepare(&other), Err(e) if e == UNPROVED));

    let build = in_memory_build(PROGRAM);
    let mut drifted = Selected::prepare(&build).unwrap();
    drifted.proof.join = drifted.proof.target;
    assert!(matches!(drifted.emit(), Err(e) if e == CONTRADICTION));

    let mut mixed = Selected::prepare(&build).unwrap();
    mixed.compiler.declare_functions().unwrap();
    assert!(matches!(mixed.emit(), Err(e) if e == CONTRADICTION));
}

#[test]
fn fs_root_image_cannot_pair_a_different_role_table_or_legacy_object() {
    let build = in_memory_build(PROGRAM);
    let proof = Selected::prepare(&build).unwrap().proof;
    // An independently compiled valid, ordinary image is not an authority.
    let ordinary = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let (old, _, _) = ordinary.compile().unwrap();
    assert!(audit::check(&old, &proof).is_err());
    let alternative = in_memory_build(&PROGRAM.replace("let applied = target.Cancel();", ""));
    let other = Selected::prepare(&alternative).unwrap().emit().unwrap().bytes;
    assert!(audit::check(&other, &proof).is_err());
}

// Use the production source loader and provenance, not the in-memory
// constructor, for the three graphs consumed by the CLI acceptance gate.
#[test]
fn fs_root_image_driver_owned_roles_are_not_interchangeable() {
    use wang_core::driver::build_native_source;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/checked_task_root");
    let mut identities = std::collections::HashSet::new();
    for (name, cancel, abort) in [
        ("ready", false, false), ("cancel", true, false), ("abort", false, true),
    ] {
        let source = build_native_source(&root.join(name), None).unwrap();
        let mut fields = Vec::new();
        let selected = Selected::from_source(&source, |bytes| fields.push(bytes.to_vec())).unwrap();
        assert!(fields.iter().any(|f| f.as_slice() == source.fingerprint()));
        assert!(identities.insert(fields));
        let generated = selected.emit().unwrap();
        assert_eq!((generated.cancel, generated.abort), (cancel, abort));
        let refs = imports(&generated.bytes);
        assert_eq!(refs.contains("wang_fs_root_cancel_v1"), cancel);
        assert_eq!(refs.contains("wang_fs_root_body_fault_v1"), abort);
        assert_eq!(refs.contains("wang_fs_root_worker_fault_v1"), name == "ready");
        assert!(refs.contains("wang_println_int"));
        assert!(!refs.contains("wang_fail") && !refs.iter().any(|n| n.starts_with("wang_task_")));
    }
}
