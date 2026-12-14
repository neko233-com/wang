//! Owned transport probes only. No stdout parsing, case protocol or native
//! image selection. This module is not part of any ordinary CLI invocation.

use super::super::windows_job::control::{self, Mode, Observation, PROBE};
use std::io::{self, Write};

const OUT: [u8; 8192] = [b'Q'; 8192];
const ERR: [u8; 8192] = [b'D'; 8192];

#[test]
#[ignore = "only the supervised self-test with its own private bootstrap"]
fn w3b_control_child() {
    control::write_probe().unwrap();
    // Deliberately keep both streams active after the control write.
    let mut out = io::stdout().lock();
    let mut err = io::stderr().lock();
    for _ in 0..4 {
        out.write_all(&OUT).unwrap();
        err.write_all(&ERR).unwrap();
    }
    out.write_all(b"out-tail\n").unwrap();
    out.flush().unwrap();
    err.write_all(b"err-tail\n").unwrap();
    err.flush().unwrap();
}

fn finished(mode: Mode) -> Observation {
    let observed = control::observe(mode).unwrap();
    let raw = &observed.capture;
    assert!(observed.admitted);
    assert_eq!(observed.active, Some(0));
    assert_eq!(observed.eof, [true; 3]);
    assert_eq!(raw.status.and_then(|s| s.code()), Some(0), "{:?}", raw.issues);
    // libtest owns a banner and result on stdout. Compare the entire user
    // region, including its suffix, independently of the control record.
    let mut expected = OUT.repeat(4);
    expected.extend_from_slice(b"out-tail\n");
    assert!(raw.stdout.windows(expected.len()).any(|v| v == expected.as_slice()));
    let mut stderr = ERR.repeat(4);
    stderr.extend_from_slice(b"err-tail\n");
    assert_eq!(raw.stderr, stderr);
    observed
}

#[test]
fn case_domain_control_owned_self_child_preserves_all_three_streams() {
    let observed = finished(Mode::Normal);
    assert!(observed.capture.issues.is_empty(), "{:?}", observed.capture.issues);
    assert!(!observed.overflow);
    assert!((6..=PROBE.len()).contains(&observed.fragments));
    assert_eq!(observed.bytes, PROBE);
}

#[test]
fn case_domain_control_size_fragment_and_short_read_refusals_keep_raw_output() {
    // The child and its fixed benign payload never change. Only the
    // supervisor's test limits change, not data supplied by a user.
    for mode in [Mode::ShortStorage, Mode::FewFragments, Mode::LongExpected] {
        let observed = finished(mode);
        assert_eq!(observed.capture.issues, ["incomplete or oversized fixture control"]);
        assert_eq!(observed.overflow, mode != Mode::LongExpected);
        assert_eq!(observed.bytes.len(), if mode == Mode::ShortStorage { 8 } else { PROBE.len() });
        assert_eq!(observed.bytes, PROBE[..observed.bytes.len()]);
    }
}

#[test]
fn case_domain_control_refusal_before_resume_reaps_the_owned_job() {
    let observed = control::observe(Mode::RefuseBeforeResume).unwrap();
    assert!(observed.admitted);
    assert_eq!(observed.active, Some(0));
    assert_eq!(observed.eof, [true; 3]);
    assert!(observed.bytes.is_empty());
    assert!(observed.capture.stdout.is_empty());
    assert!(observed.capture.stderr.is_empty());
    assert_eq!(observed.capture.status.and_then(|s| s.code()), Some(1));
    assert_eq!(observed.capture.issues,
        ["test refusal before resume", "incomplete or oversized fixture control"]);
}
