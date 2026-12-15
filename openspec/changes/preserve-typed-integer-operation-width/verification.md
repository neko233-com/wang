# Focused verification plan

Rejections are checked as source,
not executed programs.

1. `cargo test --locked --offline -j 2 -p wang-core --test checked_integer_operation_width`.
   Inspect the instruction's integer width separately from the checked
   destination. Cover five operators, signed and unsigned widths, mixed
   widths, preserved literals, narrowing and cross-family refusals.
2. Copy `tests/checked-integer-operation-width.test.wang` to an isolated
   `main.wang`. With one candidate CLI compare `wang run main.wang`,
   `wang run program.wanglib` from a fresh archive-only directory after
   `wang build-lib main.wang -o program.wanglib`, and the real AMD64
   executable built by `wang build main.wang --no-plugins -o native`.
   Expect exit zero and stdout `-128\n32767\n0\n-127\n128\n` each time.
   The fixture also checks the staged result, signed minimum division,
   negative remainder, argument widening, contextual and high-word literals.
3. `openspec validate preserve-typed-integer-operation-width --strict` and
   `openspec validate foundation --type spec --strict`.

These checks do not establish general arithmetic, standalone unary,
all shift, floating-point or other platform coverage.

## Measured Windows x64 result

Source `30191f401d5058ce4e2167fa2867fe6580caebe8`, tree
`7b3e86abab8a18bcaf00e491da92231cdbdc9611`.

- **4/4 checker tests.** One locked, offline two-job Cargo invocation
  checked signed and unsigned 8/16/32-bit plans for all five operators
  against their separate 64-bit destinations. It also checked nested
  expressions, bindings, arguments, genuine wider operands, explicit
  widening and contextual literals (including both high-word orders).
  Four rejected inputs were checked only for diagnostics. None ran.
- **5/5 consumer steps.** One default `wang-cli` build supplied the same
  executable for source, `build-lib`, `build-bin main.wang --no-plugins`
  and cold execution. No AOT runtime object was rebuilt: the original
  Types (marker `98a4f138…`), FS, Sync and Log objects were hash-checked.
  The archive was ABI 2 with one `main.wang` entry matching the fixture.
  After moving the loose copy out of the source directory, a fresh cold
  directory held only the byte-identical archive. The fifth step ran the
  actual linked AMD64 PE, not another VM invocation.
- All three executions returned 0 with the same **22 stdout bytes**
  (`-128\n32767\n0\n-127\n128\n`). The only consumer stderr was the
  cold installation line:
  `[wanglib] installed main v0.1.0 (1 module(s), entry main.wang)\n`.
  In particular, adding typed `int8` values 127 and 1 returned -128
  with or without a temporary; explicit widening first returned 128.
- **2/2 strict validations.** The change and foundation spec above passed
  with empty stderr. The checker and CLI builds emitted compiler warnings.
- All nine bounded Jobs enrolled before execution, returned 0, drained
  both streams and reached zero active members before cleanup without
  forced termination. The PE Job still reported one member at EOF, so
  the later zero, not the stream snapshot, established natural drain.

| Artifact | SHA-256 |
| --- | --- |
| Fixture | `633B5DF9FF272A32BBD766623A088E5590DFC72612BC93ED808F1BB2EC42C49B` |
| Checker test executable | `4E7E09460713988C0671FA453AAA89437B610463985DAD7E9DA087530EB10947` |
| CLI | `9A8C4A098ABAB82BFACB3EC84E015E798BF673C266F6369A7F2D96C9B8D40101` |
| Original and isolated archive | `6D01CC8DC8A319C8BEE002D75E6AC402E09C25802543EC0E20B055C6697AB62D` |
| Native pack manifest | `B20BBDF26EC031E8C19B72008C6C8F69D1AA9D89C5DEEDE84DBDE065D7880A1B` |
| Executed PE | `0AAB6A3AEA2B1653AD77B9091FCF2CC5CF60BB57DC2AA3C04DA039A421B490DF` |
| Each execution's stdout | `619EC9F8B5656ECD54F9CDE17238C8BF2B38C25336132F4E01BC0A82B409831A` |
| Combined receipt index | `A9A77731F82DE52081380F675646C1A8DD877984A4E2E404E3C93CC8108B781D` |

These results establish the tested typed binary arithmetic cases only.
They do not close the complete P0 numeric contract.
