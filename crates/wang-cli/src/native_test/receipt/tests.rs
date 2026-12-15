use super::*;

const RUN: u64 = 19;
const A: Ticket = Ticket { ordinal: 0, epoch: 1 };
const B: Ticket = Ticket { ordinal: 1, epoch: 2 };
const C: Ticket = Ticket { ordinal: 2, epoch: 3 };

fn selection() -> &'static [Entry] {
    // Only discover the healthy roots. Never link or run an image here.
    static CASES: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    CASES.get_or_init(|| {
        let src = r#"
            @test fn c_after() { Io.Println("after"); }
            @test fn a_first() { Io.Print("partial"); }
            @test fn b_middle() {}
        "#;
        let p = wang_core::driver::build_sources("main.wang", &[("main.wang".into(), src.into())])
            .unwrap();
        let entries = wang_aot::select_tests(&p, None).unwrap();
        assert_eq!(
            entries.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>(),
            ["a_first", "b_middle", "c_after"]
        );
        entries
    })
}

fn clean(code: i32) -> JobFacts {
    JobFacts {
        admitted_before_execution: true,
        clean_execution: true,
        root_reaped: true,
        active: Some(0),
        stdout_eof: true,
        stderr_eof: true,
        control_eof: true,
        exit: Some(code),
    }
}

fn records(steps: &[Step]) -> Vec<Record> {
    let binding = Binding::expected(RUN, selection());
    steps.iter().map(|&step| Record { binding, step }).collect()
}

fn end(n: usize, decision: End) -> Step {
    Step::End { opened: n, committed: n, decision }
}

fn sample(steps: &[Step], code: i32) -> Receipt<'static> {
    reduce(RUN, selection(), &records(steps), clean(code), b"\n")
}

fn done(failure: Option<Phase>) -> [Step; 7] {
    [
        Step::Open(A), Step::Quiet(A, None),
        Step::Open(B), Step::Quiet(B, failure),
        Step::Open(C), Step::Quiet(C, None),
        end(3, End::Done),
    ]
}

#[test]
fn case_domain_clean_file_and_quiet_failure_can_finish() {
    for (failure, code) in [(None, 0), (Some(Phase::Body), 1)] {
        let steps = done(failure);
        let result = sample(&steps, code);
        assert_eq!(result.decision, Ok(End::Done));
        assert!(!result.file_error());
        let failed = usize::from(failure.is_some());
        assert_eq!(result.counts(), Counts { passed: 3 - failed, failed, unrun: 0, unknown: 0 });
        assert_eq!(result.prefix.first_failure, failure.map(|phase| (B, phase)));
        assert_eq!(sample(&steps, 1 - code).decision, Err(Infra::Exit));
    }
}

#[test]
fn case_domain_admission_stop_never_invents_a_current_case() {
    let steps = done(None);
    for n in 0..3 {
        let mut before_open = steps[..2 * n].to_vec();
        before_open.push(end(n, End::Admission));
        let r = sample(&before_open, 86);
        assert_eq!(r.decision, Ok(End::Admission));
        assert!(r.file_error());
        assert_eq!(r.counts(), Counts { passed: n, failed: 0, unrun: 3 - n, unknown: 0 });
        assert_eq!(r.prefix.first_failure, None);
    }
}

#[test]
fn case_domain_deadline_failure_is_terminal_even_on_the_last_case() {
    let steps = done(None);
    for t in [A, B, C] {
        let n = t.ordinal + 1;
        let mut terminal = steps[..2 * n - 1].to_vec();
        let stop = End::Deadline(t, Phase::Body);
        terminal.push(end(n, stop));
        let r = sample(&terminal, 86);
        assert_eq!(r.decision, Ok(stop));
        assert!(r.file_error());
        assert_eq!(r.counts(), Counts { passed: n - 1, failed: 1, unrun: 3 - n, unknown: 0 });
        assert_eq!(r.prefix.first_failure, Some((t, Phase::Body)));
        assert_eq!(sample(&terminal, 1).decision, Err(Infra::Exit));
        terminal.push(Step::Open(C));
        assert_eq!(sample(&terminal, 86).decision, Err(Infra::End));
    }
}

#[test]
fn case_domain_first_failure_bytes_precede_explanation_once() {
    let steps = [
        Step::Open(A), Step::Quiet(A, Some(Phase::Init)),
        Step::Open(B), end(2, End::Deadline(B, Phase::Body)),
    ];
    let mut original = vec![b'x'; 1300];
    original[1] = 0;
    original.extend_from_slice(b"\nlater diagnostic\n");
    let r = reduce(RUN, selection(), &records(&steps), clean(86), &original);
    assert_eq!(r.prefix.first_failure, Some((A, Phase::Init)));
    assert_eq!(r.counts(), Counts { passed: 0, failed: 2, unrun: 1, unknown: 0 });
    let note = b"file stopped\n";
    assert_eq!(r.diagnostics(note), [original.as_slice(), &note[..]].concat());

    let interrupted = reduce(RUN, selection(), &records(&steps[..3]), clean(86), b"first");
    assert_eq!(interrupted.decision, Err(Infra::Incomplete));
    assert_eq!(interrupted.diagnostics(note), b"first\nfile stopped\n");
    assert_eq!(interrupted.prefix.first_failure, Some((A, Phase::Init)));
    assert_eq!(interrupted.prefix.opened, 2);
    assert_eq!(interrupted.prefix.committed, 1);
    assert_eq!(interrupted.counts(), Counts { passed: 0, failed: 0, unrun: 0, unknown: 2 });
}

#[test]
fn case_domain_uses_exact_image_run_and_ordered_selection() {
    let selected = selection();
    let valid = records(&done(None));
    let mut changed = selected.to_vec();
    changed[1].0.push_str("::other");
    let mut reordered = selected.to_vec();
    reordered.swap(0, 1);
    for other in [&changed[..], &reordered[..], &selected[..2]] {
        assert_eq!(reduce(RUN, other, &valid, clean(0), b"").decision, Err(Infra::Binding));
    }
    let original = valid[2].binding;
    for wrong in [
        Binding { version: 2, ..original },
        Binding { case_abi: 1, ..original },
        Binding { run: RUN + 1, ..original },
    ] {
        let mut changed = valid.clone();
        changed[2].binding = wrong;
        let r = reduce(RUN, selected, &changed, clean(0), b"");
        assert_eq!(r.decision, Err(Infra::Binding));
        assert_eq!(r.prefix.committed, 1);
        assert_eq!(r.counts(), Counts { passed: 0, failed: 0, unrun: 0, unknown: 2 });
    }
    assert_eq!(reduce(RUN, &[], &[], clean(0), b"").decision, Err(Infra::Binding));
}

#[test]
fn case_domain_requires_ordered_tickets_and_one_exact_terminal_boundary() {
    for bad in [
        vec![Step::Open(B)],
        vec![Step::Open(A), Step::Open(B)],
        vec![Step::Open(A), Step::Quiet(B, None)],
        vec![Step::Open(A), Step::Quiet(A, None), Step::Quiet(A, None)],
        vec![Step::Open(A), Step::Quiet(A, None), Step::Open(Ticket { epoch: 1, ..B })],
    ] {
        assert_eq!(sample(&bad, 0).decision, Err(Infra::Order));
    }
    for bad in [
        vec![end(0, End::Done)],
        vec![Step::Open(A), end(1, End::Admission)],
        vec![Step::Open(A), end(1, End::Deadline(B, Phase::Body))],
        vec![end(0, End::Admission), end(0, End::Admission)],
        vec![Step::Open(A), Step::Quiet(A, None), end(2, End::Admission)],
        vec![Step::End { opened: 0, committed: 1, decision: End::Admission }],
    ] {
        assert_eq!(sample(&bad, 86).decision, Err(Infra::End));
    }
    assert_eq!(sample(&[], 86).decision, Err(Infra::Incomplete));
    assert_eq!(sample(&done(None), 86).decision, Err(Infra::Exit));
}

#[test]
fn case_domain_job_and_domain_quiescence_do_not_imply_each_other() {
    for (input, code) in [
        (records(&done(None)), 0),
        (records(&[end(0, End::Admission)]), 86),
        (records(&[Step::Open(A), end(1, End::Deadline(A, Phase::Init))]), 86),
    ] {
        let ok = clean(code);
        for job in [
            JobFacts { admitted_before_execution: false, ..ok },
            JobFacts { clean_execution: false, ..ok },
            JobFacts { root_reaped: false, ..ok },
            JobFacts { active: Some(1), ..ok },
            JobFacts { active: None, ..ok },
            JobFacts { stdout_eof: false, ..ok },
            JobFacts { stderr_eof: false, ..ok },
            JobFacts { control_eof: false, ..ok },
            JobFacts { exit: None, ..ok },
        ] {
            let r = reduce(RUN, selection(), &input, job, b"");
            assert!(matches!(r.decision, Err(Infra::Job | Infra::Exit)));
            assert!(r.file_error());
            let c = r.counts();
            assert_eq!((c.passed, c.failed, c.unrun), (0, 0, 0));
            assert_eq!(c.unknown + r.prefix.committed, r.selected);
        }
    }
}
