//! W3b.1: private, test-only settlement rules for a *future* owned case image.
//! No decoder, transport or CLI mode. The records below are typed facts, not
//! evidence that a pipe is private. In particular stdout is not an input.
//! A real producer needs a separately reviewed, per-image ownership boundary.

use sha2::{Digest, Sha256};

type Entry = (String, String);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Binding {
    version: u16,
    case_abi: u16,
    run: u64,
    selected: usize,
    order: [u8; 32],
}

impl Binding {
    // Only the caller's already resolved selection is authoritative. Include
    // qualified identity as well as display name, without persisting either.
    fn expected(run: u64, entries: &[Entry]) -> Self {
        let mut digest = Sha256::new();
        digest.update(b"wang/native-test/ordered-selection/v1");
        for (key, name) in entries {
            for field in [key, name] {
                digest.update((field.len() as u64).to_le_bytes());
                digest.update(field.as_bytes());
            }
        }
        Self {
            version: 1,
            case_abi: 2,
            run,
            selected: entries.len(),
            order: digest.finalize().into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Ticket {
    ordinal: usize,
    epoch: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    Init,
    Body,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum End {
    Done,
    // Admission refused before opening the next selected case.
    Admission,
    // This active case reported its first failure, but did NOT reach Quiet.
    Deadline(Ticket, Phase),
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Open(Ticket),
    // Some(phase) attests the original failure was reported during that
    // phase. Missing reporting evidence or an output fault cannot be Quiet.
    Quiet(Ticket, Option<Phase>),
    End {
        opened: usize,
        committed: usize,
        decision: End,
    },
}

#[derive(Clone, Copy, Debug)]
struct Record {
    binding: Binding,
    step: Step,
}

// These are separate observations, never inferred from an exit code or
// from the domain's statement of Quiet. Reaping after a forced stop is
// necessary cleanup, not a clean execution.
#[derive(Clone, Copy, Debug)]
struct JobFacts {
    admitted_before_execution: bool,
    clean_execution: bool,
    root_reaped: bool,
    active: Option<u32>,
    stdout_eof: bool,
    stderr_eof: bool,
    control_eof: bool,
    exit: Option<i32>,
}

impl JobFacts {
    fn complete(self) -> bool {
        self.admitted_before_execution
            && self.clean_execution
            && self.root_reaped
            && self.active == Some(0)
            && self.stdout_eof
            && self.stderr_eof
            && self.control_eof
    }
}

#[derive(Debug, Eq, PartialEq)]
enum Infra {
    Binding,
    Order,
    End,
    Incomplete,
    Job,
    Exit,
}

#[derive(Debug, Default, Eq, PartialEq)]
struct Prefix {
    opened: usize,
    committed: usize,
    failed: usize,
    first_failure: Option<(Ticket, Phase)>,
}

impl Prefix {
    fn commit(&mut self, ticket: Ticket, failure: Option<Phase>) {
        self.committed += 1;
        if let Some(phase) = failure {
            self.failed += 1;
            self.first_failure.get_or_insert((ticket, phase));
        }
    }

    fn verify(
        &mut self,
        expected: Binding,
        records: &[Record],
        job: JobFacts,
    ) -> Result<End, Infra> {
        if expected.run == 0 || expected.selected == 0 {
            return Err(Infra::Binding);
        }
        if !job.admitted_before_execution {
            return Err(Infra::Job);
        }
        let mut current = None;
        let mut epoch = 0;
        for (index, record) in records.iter().enumerate() {
            if record.binding != expected {
                return Err(Infra::Binding);
            }
            match record.step {
                Step::Open(t) => {
                    if current.is_some()
                        || self.opened >= expected.selected
                        || t.ordinal != self.opened
                        || t.epoch <= epoch
                    {
                        return Err(Infra::Order);
                    }
                    current = Some(t);
                    epoch = t.epoch;
                    self.opened += 1;
                }
                Step::Quiet(t, failure) => {
                    if current != Some(t) {
                        return Err(Infra::Order);
                    }
                    self.commit(t, failure);
                    current = None;
                }
                Step::End { opened, committed, decision } => {
                    if index + 1 != records.len() || opened != self.opened || committed != opened {
                        return Err(Infra::End);
                    }
                    let exit = match decision {
                        End::Done if current.is_none() && opened == expected.selected => {
                            (self.failed != 0) as i32
                        }
                        End::Admission if current.is_none() && opened < expected.selected => 86,
                        End::Deadline(t, _) if current == Some(t) => 86,
                        _ => return Err(Infra::End),
                    };
                    if !job.complete() {
                        return Err(Infra::Job);
                    }
                    if job.exit != Some(exit) {
                        return Err(Infra::Exit);
                    }
                    // A deadline's terminal failure is only effective
                    // with the matching stop and clean process evidence.
                    if let End::Deadline(t, phase) = decision {
                        self.commit(t, Some(phase));
                    }
                    return Ok(decision);
                }
            }
        }
        Err(Infra::Incomplete)
    }
}

#[derive(Debug)]
struct Receipt<'a> {
    selected: usize,
    prefix: Prefix,
    decision: Result<End, Infra>,
    original_stderr: &'a [u8],
}

fn reduce<'a>(
    run: u64,
    entries: &[Entry],
    records: &[Record],
    job: JobFacts,
    original_stderr: &'a [u8],
) -> Receipt<'a> {
    let mut prefix = Prefix::default();
    let decision = prefix.verify(Binding::expected(run, entries), records, job);
    Receipt {
        selected: entries.len(),
        prefix,
        decision,
        original_stderr,
    }
}

#[derive(Debug, Eq, PartialEq)]
struct Counts {
    passed: usize,
    failed: usize,
    unrun: usize,
    unknown: usize,
}

impl Receipt<'_> {
    fn file_error(&self) -> bool {
        !matches!(self.decision, Ok(End::Done))
    }

    // An untrusted file keeps prefix evidence for review, but contributes
    // no case counts to the runner. Only a verified stop labels a suffix
    // unrun; on interruption even an opened case can still be unresolved.
    fn counts(&self) -> Counts {
        let pending = self.selected - self.prefix.committed;
        if self.decision.is_err() {
            return Counts {
                passed: 0,
                failed: 0,
                unrun: 0,
                unknown: pending,
            };
        }
        Counts {
            passed: self.prefix.committed - self.prefix.failed,
            failed: self.prefix.failed,
            unrun: pending,
            unknown: 0,
        }
    }

    // Do not reconstruct the first failure from a truncated message, scan
    // for delimiters or insert a second copy when explaining a file error.
    fn diagnostics(&self, file_note: &[u8]) -> Vec<u8> {
        let mut bytes = self.original_stderr.to_vec();
        if self.file_error() && !file_note.is_empty() {
            if !bytes.is_empty() && !bytes.ends_with(b"\n") {
                bytes.push(b'\n');
            }
            bytes.extend_from_slice(file_note);
        }
        bytes
    }
}

mod tests;
mod transport;
