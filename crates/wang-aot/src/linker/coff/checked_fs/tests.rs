use super::*;
use std::{env, fs, path::PathBuf};
use wang_core::driver::build_native_source;

#[test]
fn fs_root_pair_binds_the_selected_manifest() {
    let marker = assets::entry_marker();
    assert!(marker.starts_with("wang_fs_root_input_v1_"));
    assert_eq!(marker.len(), "wang_fs_root_input_v1_".len() + 64);
    println!("FS-ENTRY-MARKER={marker}");

    // Same bytes do not make slot order interchangeable. A link
    // receipt is not the digest of an unordered object set.
    let data = include_bytes!("../../../chkstk.asm");
    let mut a = Sha256::new();
    let mut b = Sha256::new();
    for i in [FS, STACK] { assets::bind(&mut a, ROLES[i], data); }
    for i in [STACK, FS] { assets::bind(&mut b, ROLES[i], data); }
    assert_ne!(a.finalize(), b.finalize());
}

fn pin(key: &str) -> Hash {
    let hex = env::var(key).expect("private receipt missing");
    assert!(hex.len() == 64 && hex.bytes().all(|v| v.is_ascii_hexdigit()));
    std::array::from_fn(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
}

// Explicitly authorized self-link only. The harness supplies a fresh
// independent directory and trusted expected build hashes. No asset
// discovery, process creation, C compiler, image execution or cache I/O.
#[test]
#[ignore = "requires the private ENTRY and stack build receipts"]
fn fs_root_pair_link_checked_source() {
    link_checked(EntryKind::Ordinary);
}

#[test]
#[ignore = "requires observed ENTRY, its own marker, and the stack receipt"]
fn fs_root_pair_link_observed_source() {
    link_checked(EntryKind::Ledger);
}

#[test]
#[ignore = "requires FSL2 cancellation ENTRY, its own marker, and the stack receipt"]
fn fs_root_pair_link_observed_cancel() {
    link_checked(EntryKind::LedgerCancel);
}

#[test]
#[ignore = "requires FSL3 abort ENTRY, its own marker, and the stack receipt"]
fn fs_root_pair_link_observed_abort() {
    link_checked(EntryKind::LedgerAbort);
}

fn link_checked(kind: EntryKind) {
    let dir = PathBuf::from(env::var_os("WANG_FS_ROOT_TRIAL").expect("missing private input"));
    assert!(dir.is_absolute() && dir.is_dir());
    let pins = Pins {
        kind,
        entry: pin("WANG_FS_ROOT_TRIAL_FS_SHA"),
        stack: pin("WANG_FS_ROOT_TRIAL_STACK_SHA"),
    };
    let project = dir.join("input");
    let source = build_native_source(&project, None).expect("checked Wang source");
    let bytes = ["entry.obj", "stack.obj", "types.obj", "sync.obj", "log.obj"]
        .map(|file| fs::read(dir.join(file)).expect("missing private object"));
    let inputs = bytes.each_ref().map(Vec::as_slice);
    // A mismatch must reject before the linker is reachable, using the
    // real, otherwise authorized inputs rather than hand-built COFF.
    let mut mismatched = inputs;
    mismatched.swap(SYNC - 1, LOG - 1);
    let err = assets::authenticate(&pins, mismatched, &mut Sha256::new()).unwrap_err();
    assert_eq!(err, "wrong sync bytes for checked FS");
    if kind != EntryKind::Ordinary {
        // Even the very same measured object is NOT an ordinary input.
        let plain = Pins { kind: EntryKind::Ordinary, ..pins };
        let err = assets::authenticate(&plain, inputs, &mut Sha256::new()).unwrap_err();
        assert_eq!(err, "unexpected or duplicate checked FS marker/owner");
    }
    if matches!(kind, EntryKind::LedgerCancel | EntryKind::LedgerAbort) {
        // All observed images bind the same source list. The additional
        // compiler flag must make their actual object roles disjoint.
        let previous = Pins { kind: EntryKind::Ledger, ..pins };
        let err = assets::authenticate(&previous, inputs, &mut Sha256::new()).unwrap_err();
        assert_eq!(err, "unexpected or duplicate checked FS marker/owner");
    }
    if kind == EntryKind::LedgerAbort {
        let previous = Pins { kind: EntryKind::LedgerCancel, ..pins };
        let err = assets::authenticate(&previous, inputs, &mut Sha256::new()).unwrap_err();
        assert_eq!(err, "unexpected or duplicate checked FS marker/owner");
        // No incidental ordinary classification, even with the same
        // CheckedNativeSource and an explicitly requested private link.
        assert!(Selected::prepare(source.build()).is_err());
    }
    let verified = pair(&source, None, &pins, inputs).expect("checked FS pre-link proof");
    assert!(verified.cache.is_none());
    let ev = &verified.closure;
    assert!(!ev.retained.is_empty());
    assert!(ev.externals.contains("ExitProcess"));
    if kind == EntryKind::LedgerCancel {
        assert!(ev.code_edges.contains("wang_fs_root_cancel_v1"));
        assert!(ev.entries.contains("wang_fs_root_cancel_v1"));
    }
    if kind == EntryKind::LedgerAbort {
        for names in [&ev.code_edges, &ev.entries] {
            assert!(names.contains("wang_fs_root_body_fault_v1"));
            assert!(!names.contains("wang_fs_root_cancel_v1"));
        }
    }
    assert!(ev.code_edges.iter().all(|n| ev.entries.contains(n)
        || matches!(n.as_str(), "__chkstk" | "_chkstk")));
    println!("FS-ENTRY-MARKER={}", assets::selected_marker(kind));
    println!("FS-GENERATED={:x}", Sha256::digest(&verified.code));
    print!("FS-LINK-INPUT=");
    for b in verified.digest.0 { print!("{b:02x}"); }
    println!();
    println!("FS-CLOSURE={ev:?}");
    let expected = ev.entries.clone();
    let path = dir.join("checked.exe");
    let result = verified.link(&path).expect("same-byte self-link");
    assert_eq!(result.kept_entries, expected);
    println!("FS-PE={:x}", Sha256::digest(fs::read(path).unwrap()));
}
