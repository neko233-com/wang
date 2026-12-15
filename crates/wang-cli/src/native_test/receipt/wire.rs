//! W3b.3. In-memory fixtures only. No transport, PE manifest or producer.
//! Only the existing reducer decides domain order, exit and Job settlement.

use super::{reduce, Binding, End, Entry, Infra, JobFacts, Phase, Receipt, Record, Step, Ticket};

const MAX_SELECTED: usize = 4096;
const HEADER: usize = 64;
const FRAME: usize = 32;

const OPEN: u8 = 1;
const QUIET: u8 = 2;
const DONE: u8 = 3;
const ADMISSION: u8 = 4;
const DEADLINE: u8 = 5;

// Both identities are local test inputs. Never select the expected entry,
// case count, allocation limit or digest from the stream being checked.
struct Wire<'a> {
    entries: &'a [Entry],
    entry: u64,
    binding: Binding,
}

impl<'a> Wire<'a> {
    fn expected(run: u64, entry: u64, entries: &'a [Entry]) -> Result<Self, Infra> {
        if run == 0 || entry == 0 || !(1..=MAX_SELECTED).contains(&entries.len()) {
            return Err(Infra::Binding);
        }
        let binding = Binding::expected(run, entries);
        // A future reducer profile cannot implicitly upgrade this grammar.
        if (binding.version, binding.case_abi) != (1, 2) {
            return Err(Infra::Binding);
        }
        Ok(Self { entries, entry, binding })
    }

    fn frame_limit(&self) -> usize {
        2 * self.binding.selected + 1
    }

    fn header(&self) -> [u8; HEADER] {
        let mut h = [0; HEADER];
        h[..4].copy_from_slice(b"WCTR");
        h[4..6].copy_from_slice(&self.binding.version.to_le_bytes());
        h[6..8].copy_from_slice(&self.binding.case_abi.to_le_bytes());
        h[8..16].copy_from_slice(&self.binding.run.to_le_bytes());
        h[16..24].copy_from_slice(&self.entry.to_le_bytes());
        h[24..28].copy_from_slice(&(self.binding.selected as u32).to_le_bytes());
        h[32..].copy_from_slice(&self.binding.order);
        h
    }

    fn frame(&self, sequence: usize, step: Step) -> Result<[u8; FRAME], Infra> {
        let mut f = [0; FRAME];
        // All narrowing below is bounded by the local selection cap.
        if sequence >= self.frame_limit() {
            return Err(Infra::Order);
        }
        f[..4].copy_from_slice(&(sequence as u32).to_le_bytes());
        let (tag, ticket, status) = match step {
            Step::Open(t) => (OPEN, Some(t), 0),
            Step::Quiet(t, failure) => (QUIET, Some(t), failure.map_or(1, failed)),
            Step::End { opened, committed, decision } => {
                if opened > self.binding.selected || committed > self.binding.selected {
                    return Err(Infra::End);
                }
                f[20..24].copy_from_slice(&(opened as u32).to_le_bytes());
                f[24..28].copy_from_slice(&(committed as u32).to_le_bytes());
                match decision {
                    End::Done => (DONE, None, 0),
                    End::Admission => (ADMISSION, None, 0),
                    End::Deadline(t, phase) => (DEADLINE, Some(t), failed(phase)),
                }
            }
        };
        f[4] = tag;
        f[5] = status;
        if let Some(t) = ticket {
            if t.epoch == 0 || t.ordinal >= self.binding.selected {
                return Err(Infra::Order);
            }
            f[8..16].copy_from_slice(&t.epoch.to_le_bytes());
            f[16..20].copy_from_slice(&(t.ordinal as u32).to_le_bytes());
        }
        Ok(f)
    }

    // Reference serializer for typed fixtures, not a verdict on their effects.
    fn encode(&self, steps: &[Step]) -> Result<Vec<u8>, Infra> {
        if steps.is_empty() || steps.len() > self.frame_limit() {
            return Err(Infra::End);
        }
        let mut bytes = Vec::with_capacity(HEADER + FRAME * steps.len());
        bytes.extend_from_slice(&self.header());
        for (i, &step) in steps.iter().enumerate() {
            if matches!(step, Step::End { .. }) != (i + 1 == steps.len()) {
                return Err(Infra::End);
            }
            bytes.extend_from_slice(&self.frame(i, step)?);
        }
        Ok(bytes)
    }

    fn parse_frame(&self, i: usize, f: &[u8; FRAME]) -> Result<Step, Infra> {
        let ticket = Ticket {
            epoch: u64::from_le_bytes(f[8..16].try_into().unwrap()),
            ordinal: u32::from_le_bytes(f[16..20].try_into().unwrap()) as usize,
        };
        let end = |decision| Step::End {
            opened: u32::from_le_bytes(f[20..24].try_into().unwrap()) as usize,
            committed: u32::from_le_bytes(f[24..28].try_into().unwrap()) as usize,
            decision,
        };
        let step = match (f[4], f[5]) {
            (OPEN, 0) => Step::Open(ticket),
            (QUIET, 1) => Step::Quiet(ticket, None),
            (QUIET, status) => Step::Quiet(ticket, Some(phase(status)?)),
            (DONE, 0) => end(End::Done),
            (ADMISSION, 0) => end(End::Admission),
            (DEADLINE, status) => end(End::Deadline(ticket, phase(status)?)),
            _ => return Err(Infra::Order),
        };
        // Also checks sequence, reserved bytes and ALL tag-specific unused fields.
        if self.frame(i, step)? != *f {
            return Err(Infra::Order);
        }
        Ok(step)
    }

    // Keep complete prefix events for diagnostics. Never pass an End on a
    // truncated/oversized stream or before the exact final byte.
    fn parse(&self, bytes: &[u8], records: &mut Vec<Record>) -> Result<(), Infra> {
        if bytes.len() < HEADER {
            return Err(Infra::Incomplete);
        }
        if bytes[..HEADER] != self.header() {
            return Err(Infra::Binding);
        }
        let body = &bytes[HEADER..];
        if body.len() > FRAME * self.frame_limit() {
            return Err(Infra::End);
        }
        for (i, chunk) in body.chunks_exact(FRAME).enumerate() {
            let step = self.parse_frame(i, chunk.try_into().unwrap())?;
            let terminal = matches!(step, Step::End { .. });
            if terminal && (i + 1) * FRAME != body.len() {
                return Err(Infra::End);
            }
            records.push(Record { binding: self.binding, step });
            if terminal {
                return Ok(());
            }
        }
        Err(Infra::Incomplete)
    }

    fn inspect<'s>(&self, bytes: &[u8], job: JobFacts, stderr: &'s [u8]) -> Receipt<'s> {
        let mut records = Vec::new();
        let parsed = self.parse(bytes, &mut records);
        let mut result = reduce(self.binding.run, self.entries, &records, job, stderr);
        // Parsing can veto a result, never grant success or override a
        // prior reducer error (for example, missing process admission).
        if let Err(issue) = parsed {
            if matches!(result.decision, Ok(_) | Err(Infra::Incomplete)) {
                result.decision = Err(issue);
            }
        }
        result
    }
}

fn failed(phase: Phase) -> u8 {
    match phase {
        Phase::Init => 2,
        Phase::Body => 3,
    }
}

fn phase(status: u8) -> Result<Phase, Infra> {
    match status {
        2 => Ok(Phase::Init),
        3 => Ok(Phase::Body),
        _ => Err(Infra::Order),
    }
}

mod tests {
    use super::*;
    use super::super::Counts;

    // Synthetic in-memory selection. The opaque entry is NOT an address,
    // native symbol or claim that a PE has been verified.
    const RUN: u64 = 0x0807_0605_0403_0201;
    const ENTRY: u64 = 0x100f_0e0d_0c0b_0a09;
    const A: Ticket = Ticket { ordinal: 0, epoch: 4 };
    const B: Ticket = Ticket { ordinal: 1, epoch: 9 };

    fn selected() -> [Entry; 2] {
        [
            ("m0::alpha".into(), "alpha".into()),
            ("m0::beta".into(), "beta".into()),
        ]
    }

    fn observed(exit: i32) -> JobFacts {
        JobFacts {
            admitted_before_execution: true,
            clean_execution: true,
            root_reaped: true,
            active: Some(0),
            stdout_eof: true,
            stderr_eof: true,
            control_eof: true,
            exit: Some(exit),
        }
    }

    fn end(n: usize, decision: End) -> Step {
        Step::End { opened: n, committed: n, decision }
    }

    fn done() -> [Step; 5] {
        [
            Step::Open(A),
            Step::Quiet(A, None),
            Step::Open(B),
            Step::Quiet(B, None),
            end(2, End::Done),
        ]
    }

    #[test]
    fn wire_v1_pins_ordered_selection_and_clean_file_bytes() {
        let entries = selected();
        let wire = Wire::expected(RUN, ENTRY, &entries).unwrap();
        let bytes = wire.encode(&done()).unwrap();
        let header: [u8; 64] = [
            b'W', b'C', b'T', b'R', 1, 0, 2, 0,
            1, 2, 3, 4, 5, 6, 7, 8,
            9, 10, 11, 12, 13, 14, 15, 16,
            2, 0, 0, 0, 0, 0, 0, 0,
            0x5d, 0xae, 0xab, 0x74, 0x65, 0xe8, 0x8e, 0x92,
            0xb4, 0x2b, 0x3f, 0xf3, 0xe7, 0x36, 0xcf, 0x83,
            0x81, 0x14, 0x9f, 0xe0, 0xb9, 0xee, 0xaf, 0x92,
            0xd1, 0x43, 0x6b, 0x4c, 0x5a, 0xb4, 0x31, 0x35,
        ];
        // Independent fixture, eight little-endian u32 words per event.
        let events: [[u32; 8]; 5] = [
            [0, 0x001, 4, 0, 0, 0, 0, 0],
            [1, 0x102, 4, 0, 0, 0, 0, 0],
            [2, 0x001, 9, 0, 1, 0, 0, 0],
            [3, 0x102, 9, 0, 1, 0, 0, 0],
            [4, 0x003, 0, 0, 0, 2, 2, 0],
        ];
        let mut golden = header.to_vec();
        for word in events.into_iter().flatten() {
            golden.extend_from_slice(&word.to_le_bytes());
        }
        assert_eq!(bytes, golden);
        let r = wire.inspect(&golden, observed(0), b"");
        assert_eq!(r.decision, Ok(End::Done));
        assert_eq!(r.counts(), Counts { passed: 2, failed: 0, unrun: 0, unknown: 0 });
    }

    #[test]
    fn wire_v1_quiet_and_stop_outcomes_need_their_own_exit_and_job() {
        let entries = selected();
        let wire = Wire::expected(RUN, ENTRY, &entries).unwrap();
        let mut full = done();
        full[1] = Step::Quiet(A, Some(Phase::Init));
        let bytes = wire.encode(&full).unwrap();
        assert_eq!(&bytes[100..104], &[2, 2, 0, 0]); // Quiet: Init
        let failed = wire.inspect(&bytes, observed(1), b"init\n");
        assert_eq!(failed.decision, Ok(End::Done));
        assert_eq!(failed.prefix.first_failure, Some((A, Phase::Init)));

        let admission = wire.encode(&[full[0], full[1], end(1, End::Admission)]).unwrap();
        assert_eq!(&admission[132..136], &[4, 0, 0, 0]); // Admission
        let r = wire.inspect(&admission, observed(86), b"init\n");
        assert_eq!(r.decision, Ok(End::Admission));
        assert_eq!(r.counts(), Counts { passed: 0, failed: 1, unrun: 1, unknown: 0 });

        let stop = End::Deadline(B, Phase::Body);
        let bytes = wire.encode(&[full[0], full[1], full[2], end(2, stop)]).unwrap();
        assert_eq!(&bytes[164..168], &[5, 3, 0, 0]); // Deadline: Body
        let original = b"init\nbody\n";
        let r = wire.inspect(&bytes, observed(86), original);
        assert_eq!(r.decision, Ok(stop));
        assert!(r.file_error());
        assert_eq!(r.prefix.first_failure, Some((A, Phase::Init)));
        assert_eq!(r.counts(), Counts { passed: 0, failed: 2, unrun: 0, unknown: 0 });
        assert_eq!(r.diagnostics(b"stopped\n").as_slice(), b"init\nbody\nstopped\n");

        for job in [
            observed(1),
            JobFacts { active: Some(1), ..observed(86) },
            JobFacts { control_eof: false, ..observed(86) },
        ] {
            let r = wire.inspect(&bytes, job, original);
            assert!(matches!(r.decision, Err(Infra::Exit | Infra::Job)));
            assert_eq!(r.prefix.committed, 1);
            assert_eq!(r.counts(), Counts { passed: 0, failed: 0, unrun: 0, unknown: 1 });
        }
    }

    #[test]
    fn wire_v1_keeps_versions_entry_and_order_local() {
        let entries = selected();
        let bytes = Wire::expected(RUN, ENTRY, &entries).unwrap().encode(&done()).unwrap();
        let mut swapped = selected();
        swapped.swap(0, 1);
        let mut renamed = selected();
        renamed[0].0 = "m1::alpha".into();
        for local in [
            Wire::expected(RUN, ENTRY, &swapped),
            Wire::expected(RUN, ENTRY, &renamed),
            Wire::expected(RUN + 1, ENTRY, &entries),
            Wire::expected(RUN, ENTRY + 1, &entries),
        ] {
            let r = local.unwrap().inspect(&bytes, observed(0), b"");
            assert_eq!(r.decision, Err(Infra::Binding));
            assert_eq!(r.prefix.opened, 0);
        }
        let wire = Wire::expected(RUN, ENTRY, &entries).unwrap();
        for (offset, previous) in [(4, 0), (6, 1)] {
            let mut stale = bytes.clone();
            stale[offset] = previous;
            assert_eq!(wire.inspect(&stale, observed(0), b"").decision, Err(Infra::Binding));
        }
        assert!(Wire::expected(0, ENTRY, &entries).is_err());
        assert!(Wire::expected(RUN, 0, &entries).is_err());
        assert!(Wire::expected(RUN, ENTRY, &[]).is_err());
        let large = vec![entries[0].clone(); MAX_SELECTED + 1];
        assert!(Wire::expected(RUN, ENTRY, &large).is_err());
        let limit = Wire::expected(RUN, ENTRY, &large[..MAX_SELECTED]).unwrap();
        assert_eq!(HEADER + FRAME * limit.frame_limit(), 262_240);
    }

    #[test]
    fn wire_v1_partial_status_never_confirms_a_suffix_or_deadline() {
        let entries = selected();
        let wire = Wire::expected(RUN, ENTRY, &entries).unwrap();
        let bytes = wire.encode(&[
            Step::Open(A),
            Step::Quiet(A, Some(Phase::Body)),
            Step::Open(B),
            end(2, End::Deadline(B, Phase::Init)),
        ]).unwrap();
        for n in 0..bytes.len() {
            let r = wire.inspect(&bytes[..n], observed(86), b"body\n");
            assert_eq!(r.decision, Err(Infra::Incomplete));
            let known = usize::from(n >= HEADER + 2 * FRAME);
            assert_eq!(r.prefix.committed, known);
            assert_eq!(r.counts(), Counts { passed: 0, failed: 0, unrun: 0, unknown: 2 - known });
            assert_eq!(r.diagnostics(b"").as_slice(), b"body\n");
        }
    }
}
