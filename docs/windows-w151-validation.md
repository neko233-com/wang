# W151: Win64 standalone Set, SDK lifecycle, and focused VM paths

Foshan ran three exact in-process Rust tests in one shared wave against
`3b5ef11bbc3ceded2063527df2ad1d273f7728aa`. All passed, with an actual
34.234 ms of overlapping process lifetimes. They cover:

- Ordinary VM Join in selected parenthesized `if`/`while` conditions reached
  through checked short-circuit operators. The live lexical graph is checked
  after the selected Task operand. Skipped operands are not evaluated.
- A **private, test-only** Task observer prototype. The measured ordinary
  worker, parent, child, waiter, and observer ownership cohort retires the
  exact slot. The public Task registry and Win64/native ownership are not
  changed by this experiment.
- The Rust-side checked C ABI v1 layouts and status values. The local
  Windows SDK ZIP was built separately from the frozen current ordinary
  Embed DLL/import library, tracked public header, and MIT license.

The first SDK client build stopped on a C11 incompatibility in the fixture.
The amended client was built and linked once. Its disjoint MSVC process ran
for 0.510 s while the one initial Cargo process was live. A Rust test-source
API correction enabled the succeeding 11.613 s Cargo run. The new AOT role
was rebuilt; three unchanged pure roles and the SDK DLL/import library carry
authenticated prior producer bytes and the current Cargo cache events.

The first Set linker test produced a COFF and PE, but its measurement
mistook raw file alignment for an overlay. The amended **test only** uses
actual section-table raw extents. The amended AOT-only compile took 11.632 s
and the one amended LinkOnly test then passed on
`5cae67685daea9e0e9b9ac13233292a4d5a2716f`. The new actual artifacts
are byte-identical to those measured before the oracle fix. The new PE is
12800 bytes, AMD64 CUI, entry inside .text, no export or overlay, and only
named kernel32 imports. The generated COFF calls the original Types-owned
membership helpers. No SDK compilation, packaging, in-process test, or
successful C client build was repeated because of the AOT oracle change.

Two independent native processes then shared a start gate and **both
passed**, with an observed 24.272 ms of simultaneous execution:

| Native case | PID | Oracle |
| --- | ---: | --- |
| Source-free Set program | 9492 | Three exact LF stdout lines: `left`, `right`, `set-equality: checked scalar membership`. |
| Explicit C SDK client | 91776 | Two true load/init/callback/handle-cleanup/shutdown/unload cycles, including ABI refusal and fresh state; one exact LF success line. |

Both native jobs exited zero with dual EOF, empty stderr, no forced
cleanup, and no remaining processes. The SDK test uses the exact
absolute extracted DLL path and does not link through the Wang import
library. Neither package nor Windows was installed or released. This
does not sign off all await contexts, production Task observer collection,
general native/VM parity, Windows, or any other platform.

Evidence SHA-256: pure matrix
`137900BF83CAF04648039919B7AEF4CF16AEE1C03D102171EEEF70BDBEA1F592`;
local SDK extraction `59C30C1778921C0E280292FCC41CC148B392023F228749FD60DD03E41643E5F0`;
native C compile `5406D6E903EC91393BC49B7E0404695843024C8AB904F5F6DAB0B2C4640CD5FD`;
corrected link `C72D389D797E357B9693F5C3F94481CE397CBD19F7E4DBFAEF47487319EF776F`;
native pair `792C1D075AB36E685F32A81889017CA4E78F4AE0F1C630D0258623A5E2ECDFF3`;
strict condition scope `0D0221CDB876FF5C891E98834F057A47286F16F4E79878AC06DECCAC7088334E`.
