//! Inactive W3b encoder model. Not included by the compiler, runtime or CLI.
//! There is no production constructor for any effect witness. Only a trusted
//! owner could bind the actual ordered roots and mint these one-shot proofs.
//! The IDs and order digest go on the wire, but never establish authority.
#![cfg(test)]

use core::num::NonZeroU64;

// Non-zero-sized so references to different selected positions are distinct.
// A future issuer must bind each position to its actual resolved call edge.
struct Position(u32);
struct Pair {
    run: NonZeroU64,
    entry: NonZeroU64,
    order: [u8; 32],
    roots: [Position; 2],
}
struct Ticket<'a> {
    root: &'a Position,
    epoch: NonZeroU64,
}

// Private, deliberately not Copy or Clone. No flags, names or decoded events
// are accepted here. The sink is already owned and exclusive to this run.
struct Begin<'a, S>(&'a Pair, S);
struct Admitted<'a>(&'a Ticket<'a>);
struct RetiredPassAndOutputWritten<'a>(&'a Ticket<'a>);
struct BothQuietAndOutputComplete<'a>([&'a Ticket<'a>; 2]);

mod leaf {
    use super::{Admitted, Begin, BothQuietAndOutputComplete, Pair, RetiredPassAndOutputWritten, Ticket};
    use core::ptr;

    pub(super) struct Emission<'a, S> {
        pair: &'a Pair,
        sink: S,
        active: Option<&'a Ticket<'a>>,
        quiet: [Option<&'a Ticket<'a>>; 2],
        next: usize,
    }

    impl<'a, S: FnMut(&[u8]) -> Option<usize>> Emission<'a, S> {
        // Every transition takes ownership. A refusal, write error, or non-exact
        // count discards the continuation. No retry, implicit close or Drop write.
        fn write(mut self, bytes: &[u8]) -> Option<Self> {
            ((self.sink)(bytes) == Some(bytes.len())).then_some(self)
        }

        pub(super) fn begin(Begin(pair, sink): Begin<'a, S>) -> Option<Self> {
            if pair.roots[0].0 != 0 || pair.roots[1].0 != 1 {
                return None;
            }
            let mut h = [0u8; 64];
            h[..4].copy_from_slice(b"WCTR");
            h[4..6].copy_from_slice(&1u16.to_le_bytes());
            h[6..8].copy_from_slice(&2u16.to_le_bytes());
            h[8..16].copy_from_slice(&pair.run.get().to_le_bytes());
            h[16..24].copy_from_slice(&pair.entry.get().to_le_bytes());
            h[24..28].copy_from_slice(&2u32.to_le_bytes());
            h[32..].copy_from_slice(&pair.order);
            Self { pair, sink, active: None, quiet: [None; 2], next: 0 }.write(&h)
        }

        fn ticket_frame(t: &Ticket<'_>) -> [u8; 32] {
            let mut f = [0u8; 32];
            f[8..16].copy_from_slice(&t.epoch.get().to_le_bytes());
            f[16..20].copy_from_slice(&t.root.0.to_le_bytes());
            f
        }

        pub(super) fn open(mut self, Admitted(t): Admitted<'a>) -> Option<Self> {
            if self.active.is_some() || !ptr::eq(t.root, self.pair.roots.get(self.next)?) {
                return None;
            }
            if self.next == 1 && t.epoch <= self.quiet[0]?.epoch {
                return None;
            }
            let mut f = Self::ticket_frame(t);
            f[0..4].copy_from_slice(&(2 * t.root.0).to_le_bytes());
            f[4] = 1;
            self.active = Some(t);
            self.write(&f)
        }

        pub(super) fn quiet(mut self, proof: RetiredPassAndOutputWritten<'a>) -> Option<Self> {
            let t = self.active.take()?;
            if !ptr::eq(t, proof.0) {
                return None;
            }
            let mut f = Self::ticket_frame(t);
            f[0..4].copy_from_slice(&(2 * t.root.0 + 1).to_le_bytes());
            f[4] = 2;
            f[5] = 1;
            self.quiet[self.next] = Some(t);
            self.next += 1;
            self.write(&f)
        }

        pub(super) fn done(self, proof: BothQuietAndOutputComplete<'a>) -> Option<()> {
            if self.active.is_some() || self.next != 2
                || !ptr::eq(self.quiet[0]?, proof.0[0])
                || !ptr::eq(self.quiet[1]?, proof.0[1])
            {
                return None;
            }
            let mut f = [0u8; 32];
            f[..4].copy_from_slice(&4u32.to_le_bytes());
            f[4] = 3;
            f[20..24].copy_from_slice(&2u32.to_le_bytes());
            f[24..28].copy_from_slice(&2u32.to_le_bytes());
            self.write(&f).map(|_| ())
        }
    }
}

#[test]
fn receipt_leaf_matches_the_healthy_wire_vector() {
    // Synthetic effects only. No PE, bootstrap, command, channel or Job.
    let pair = Pair {
        run: NonZeroU64::new(0x0807_0605_0403_0201).unwrap(),
        entry: NonZeroU64::new(0x100f_0e0d_0c0b_0a09).unwrap(),
        order: [
            0x5d, 0xae, 0xab, 0x74, 0x65, 0xe8, 0x8e, 0x92,
            0xb4, 0x2b, 0x3f, 0xf3, 0xe7, 0x36, 0xcf, 0x83,
            0x81, 0x14, 0x9f, 0xe0, 0xb9, 0xee, 0xaf, 0x92,
            0xd1, 0x43, 0x6b, 0x4c, 0x5a, 0xb4, 0x31, 0x35,
        ],
        roots: [Position(0), Position(1)],
    };
    let a = Ticket { root: &pair.roots[0], epoch: NonZeroU64::new(4).unwrap() };
    let b = Ticket { root: &pair.roots[1], epoch: NonZeroU64::new(9).unwrap() };
    let mut bytes = Vec::new();
    let mut lengths = Vec::new();
    let sink = |block: &[u8]| {
        lengths.push(block.len());
        bytes.extend_from_slice(block);
        Some(block.len())
    };
    leaf::Emission::begin(Begin(&pair, sink)).unwrap()
        .open(Admitted(&a)).unwrap()
        .quiet(RetiredPassAndOutputWritten(&a)).unwrap()
        .open(Admitted(&b)).unwrap()
        .quiet(RetiredPassAndOutputWritten(&b)).unwrap()
        .done(BothQuietAndOutputComplete([&a, &b])).unwrap();
    assert_eq!(lengths, [64, 32, 32, 32, 32, 32]);
    // Independent fixed bytes: header then Open, Quiet(pass), Open,
    // Quiet(pass), Done(2,2), in order. Not derived from the encoder.
    let expected = concat!(
        "57435452010002000102030405060708090a0b0c0d0e0f100200000000000000",
        "5daeab7465e88e92b42b3ff3e736cf8381149fe0b9eeaf92d1436b4c5ab43135",
        "0000000001000000040000000000000000000000000000000000000000000000",
        "0100000002010000040000000000000000000000000000000000000000000000",
        "0200000001000000090000000000000001000000000000000000000000000000",
        "0300000002010000090000000000000001000000000000000000000000000000",
        "0400000003000000000000000000000000000000020000000200000000000000",
    );
    assert_eq!(bytes.len(), 224);
    assert_eq!(bytes.iter().map(|b| format!("{b:02x}")).collect::<String>(), expected);
}
