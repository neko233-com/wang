//! Test-only build input for a future receipt producer. A linked *case*
//! compiler proves the selected roots, not the presence of a receipt writer.
//! No serializer, object emission, linker call or launcher lives here.

use crate::{select_tests, tests::in_memory_build, AotCompiler, RetainedBy};
use cranelift_module::FuncId;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::num::NonZeroU64;
use wang_core::driver::Build;

const PAIR: &str = include_str!("../../tests/fixtures/receipt_pair.wang");
const MAX_SELECTED: usize = 4096;

// A request to bind this label in the future generated entry. Not an
// address, a function key, an observed image ID or a per-launch run ID.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct EntryLabel(NonZeroU64);

struct PendingImage<'a> {
    compiler: AotCompiler<'a>,
    requested_entry: EntryLabel,
    profile: (u16, u16), // receipt version, case ABI
    source_sha256: [u8; 32],
    order_sha256: [u8; 32],
    // Position is the ordinal in compiler.test_entries. These declarations
    // are meaningful only inside the same compiler, never in a saved file.
    roots: Vec<FuncId>,
}

impl<'a> PendingImage<'a> {
    fn prepare(build: &'a Build, requested_entry: EntryLabel) -> Result<Self, String> {
        // The first paired probe is a single, unpruned, in-memory module.
        // Do not substitute a second source, or hash only the entry of a graph.
        let p = build.program.as_ref();
        let [module] = p.modules.as_slice() else {
            return Err("expected a single receipt source".into());
        };
        if module.id != p.entry
            || !build.single_file
            || !build.files.is_empty()
            || !build.watch_paths.is_empty()
            || build.allowed_modules.is_some()
            || !build.pruned_modules.is_empty()
        {
            return Err("unexpected receipt entry or module policy".into());
        }
        let selected = select_tests(p, None)?;
        if !(1..=MAX_SELECTED).contains(&selected.len()) {
            return Err("receipt selection out of bounds".into());
        }
        let compiler = AotCompiler::linked_case_image(build, selected)?;
        if !compiler.has_linked_case_image() || !compiler.self_link_win64 || !compiler.test_mode {
            return Err("receipt selection requires a private Win64 linked case image".into());
        }

        // Hash the exact list used by emit_test_main. No secondary sort or
        // deduplication, and no input from printed names or received bytes.
        let mut order = Sha256::new();
        order.update(b"wang/native-test/ordered-selection/v1");
        let mut roots = Vec::with_capacity(compiler.test_entries.len());
        let mut seen = HashSet::new();
        for (key, name) in &compiler.test_entries {
            let f = p.functions.get(key).ok_or("missing selected case")?;
            let (id, signature) = compiler.funcs.get(key).ok_or("missing case declaration")?;
            if &f.key != key
                || &f.name != name
                || f.module != module.id
                || compiler.retained_by.get(key) != Some(&RetainedBy::Entry)
                || !signature.params.is_empty()
                || !signature.returns.is_empty()
                || !seen.insert(*id)
            {
                return Err("selected case declaration mismatch".into());
            }
            roots.push(*id);
            for field in [key, name] {
                order.update((field.len() as u64).to_le_bytes());
                order.update(field.as_bytes());
            }
        }
        if compiler.funcs.values().filter(|(id, _)| seen.contains(id)).count() != roots.len() {
            return Err("selected case shares a declaration".into());
        }
        Ok(Self {
            compiler,
            requested_entry,
            profile: (1, 2),
            source_sha256: Sha256::digest(module.source.text.as_bytes()).into(),
            order_sha256: order.finalize().into(),
            roots,
        })
    }
}

#[test]
fn win64_receipt_selection_matches_the_two_case_wire_fixture() {
    let build = in_memory_build(PAIR);
    let entry = EntryLabel(NonZeroU64::new(0x100f_0e0d_0c0b_0a09).unwrap());
    let pending = PendingImage::prepare(&build, entry).unwrap();
    let compiler = &pending.compiler;
    assert_eq!(pending.requested_entry, entry);
    assert_eq!(pending.profile, (1, 2));
    let entries: Vec<_> = compiler.test_entries.iter()
        .map(|(key, name)| (key.as_str(), name.as_str()))
        .collect();
    assert_eq!(entries, [("m0::alpha", "alpha"), ("m0::beta", "beta")]);
    assert_eq!(pending.roots, [compiler.funcs["m0::alpha"].0, compiler.funcs["m0::beta"].0]);
    // Cross-check the independent CLI fixture, not a decoder supplied by it.
    assert_eq!(pending.order_sha256, [
        0x5d, 0xae, 0xab, 0x74, 0x65, 0xe8, 0x8e, 0x92,
        0xb4, 0x2b, 0x3f, 0xf3, 0xe7, 0x36, 0xcf, 0x83,
        0x81, 0x14, 0x9f, 0xe0, 0xb9, 0xee, 0xaf, 0x92,
        0xd1, 0x43, 0x6b, 0x4c, 0x5a, 0xb4, 0x31, 0x35,
    ]);
    assert_eq!(pending.source_sha256, [
        0xb4, 0x8e, 0x91, 0x06, 0x8a, 0xed, 0x2a, 0x83,
        0x31, 0x5a, 0x4c, 0x1c, 0xe7, 0xfb, 0x28, 0x53,
        0x21, 0xaf, 0xb7, 0x22, 0xea, 0x43, 0xc3, 0x70,
        0x2f, 0x2a, 0xfa, 0xf2, 0x75, 0x8f, 0xd6, 0x51,
    ]);
}
