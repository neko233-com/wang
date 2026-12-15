# Focused verification plan

No rejected source is an executable fixture.

- `cargo test --locked --offline -j 2 -p wang-core --test global_interface_initialization`
  uses the normal source checker. Inspect the exact root span, reader and
  declaration notes, argument precedence and the independent qualified bindings.
- Copy only `tests/f2-global-interface-read.test.wang` to a fresh `main.wang`.
  Compare `wang run main.wang`, a source-free `wang run program.wanglib` after
  `wang build-lib main.wang -o program.wanglib`, and a fresh AMD64 executable
  from `wang build main.wang --no-plugins -o native`. Use the same candidate
  compiler and isolated archive directory. Expected stdout: `12\n23\n`,
  exit zero. The first implementation runs before the view exists; the
  second is reached through a stable alias only after the view is initialized.
- `openspec validate check-immutable-interface-initializers --strict`
- `openspec validate language-core --type spec --strict`

This evidence covers only these statically proven interface edges and
their positive consumer, not unknown dynamic receivers or all nullability.

## Measured Windows x64 result

Candidate `a35189a6066183d952761c0a235ab09180b976a2`, tree
`59037c74326de543b0a7ccafba30afc8f9f83f87`. Both groups shared one core
invocation, followed by one default CLI build:

```text
cargo test --locked --offline -j 2 -p wang-core --test global_interface_initialization --test async_view_carriers --message-format=json-render-diagnostics -- --nocapture --test-threads=1
cargo build --locked --offline -j 2 -p wang-cli --bin wang --message-format=json-render-diagnostics
```

- `global_interface_initialization`: 4/4. A changed implementation and an
  alias reached through a helper reported `E_GLOBAL_INIT_ORDER` at the
  outer call with the selected reader and declaration notes. Argument
  and receiver order, module identity, a skipped call and a mutable
  receiver were checked separately. Rejections were never executed.
  The other [six checker cases](../reject-async-view-carriers/verification.md)
  are unrelated to the consumer below.
- Only `tests/f2-global-interface-read.test.wang` was executed. The actual
  native command was `wang build-bin main.wang --no-plugins -o native`.
  The ABI 2 archive contained one entry, `main.wang`. The loose source
  copy was moved out of the source directory before cold execution. The
  fresh cold directory held only a byte-identical copy of the archive.
- Source VM, isolated cold VM and the generated AMD64 PE all returned 0
  and emitted exactly six stdout bytes (`12\n23\n`). The only stderr was
  the cold installation line, exactly
  `[wanglib] installed main v0.1.0 (1 module(s), entry main.wang)\n`.
  Both scoped strict commands above passed without stderr.
- Nine bounded Jobs (core, CLI, five consumer steps and two validations)
  enrolled roots before execution. All returned 0 with both streams
  drained and reached zero active processes naturally before cleanup.
  Cold and PE each briefly showed one active process at root exit; PE
  still showed one at EOF. Neither observation was used as a drain signal.

| Artifact | SHA-256 |
| --- | --- |
| Fixture | `889B1285A15E377864711086F9E81DC0C4E449251FA94B2220883EC6A61C7055` |
| Shared CLI | `753D54BF2FBBCA53EE17A5B8D18B582502EA8E3C7A90BE177752A931FD0A48DB` |
| Original and isolated archive | `4F24DD2D618FEC550A8D470D7A402B2053C7F9A549CFED5B95F8324ED54AD485` |
| Native pack manifest | `31A3B7C6CCC3FA7D7EF2667F231DBF245AD9FF697AFE6EEBBE85E44FB12E8E37` |
| Executed PE | `EDC94B6BFB986D3872AE9D13D85967A8DCBDF789639F882C8C9BA464B2B4656B` |
| Each consumer stdout | `3F86D27058AA0C0149A1205FF35C5F8E6DCFFCBA43634AABE027543F205B378E` |
| Five-step receipt | `575C05E6B4F05CB9B879B7541EE3F12627C52B883AD05288812B134F76DB10FF` |
| Combined receipt index | `25B6147C60042E4BCC1A694858803176163400F2A7EFBF14E7F3C7AD70F82696` |

This covers only statically proven immutable initialization edges. It does
not establish dispatch targets for changing or unknown receivers, all
nullability cases, or behavior on any other platform.
