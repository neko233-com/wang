# S3.1 private Windows checker and worker receipt

One isolated Foshan run starting 2026-12-14 22:55:55 UTC; evidence directory
`s31-core-b80c482`. This is **not** a CLI, native artifact, default-off or
production-compatibility result.

| Git reference | Object |
| --- | --- |
| private S3 base | `dad59596171b35142d6e4d259b1a6d96e7913eb6` |
| fixture freeze | `bc944e9f7b83b0e376b1f4d79b1cf379b6db2ea7` |
| clean tested HEAD | `b80c482146ecef52b1b4db9325beb9c403f4e123` |
| tested tree | `52ecda64c8294e54ede8c2968be9239256c3f753` |

The [single invocation](tasks.md) used a fresh private `target-opt`, no
incremental compilation, debug info off for dev/test, no RUSTFLAGS and only
`WANG_P01_TYPED_ASYNC=1` among Wang environment variables. The 360 s
BeforeExecution Job recorded Cargo exit 0 at 76,533 ms. Both streams and
the exit snapshot were saved before cleanup. One remaining owned process
after the grace period was stopped inside that Job only; final Active=0,
reaped=true, elapsed 78,409 ms. No process or stream timeout. No retry.

## Result

- Worker tests: 3 passed, 176 filtered. At seed 4 the true arm supplied
  21 and the channel yielded 28, 46. At seed 7 the false arm supplied 28
  and yielded 14, 32. The untaken division by zero in each case was inert.
  Reversing the predicate at seed 4 produced only 28, then Failed without
  a second registration or replay. The first observer pin was released.
  Across the run stderr contained exactly one deliberate
  `wang: task panic: division by zero` and three unused-item warnings
  (also reported as duplicates for the lib test).
- Checker tests: 4 passed, 21 filtered. Both arms contributed to lexical
  liveness; masks were 31 then 7, carry/kill/birth 1/30/6. The eleventh
  live read, invalid patterns and alternate entry shapes were rejected.
  In-memory ABI3 encode/open and altered program controls checked that
  unchanged slot masks cannot authorize stale truth order or arm IDs.
  No source-free CLI archive was run.

## SHA-256: checked-out inputs and executables

Paths under `crates/wang-core` are relative to that crate; source hashes
are the local file bytes. `snapshot.json` also records the Git blob IDs.

```text
BC681817962DADB598C36AEA26A0F8977538E66EA54A2F9B2AB931DDF8DDC826  Cargo.lock (workspace)
41A660FBB42384B920959D66EE00C4AEB79A5CEAB94C89F8B6517DD3B3ACF74D  src/ir/typed_child/pipeline.rs
4B15689FB52D1F0A55C9660790C26D7C3DA4F3850B9AA8491858153505C6215D  src/scheduler/resume_tests/typed_graph/serial.rs
7277244FE08289A41C2C1D08D3EF6CCA7EDCE586E7EF4F1D488A54EC28948230  tests/checked_async_child.rs
41A1ACAE5991234B9942CC17761529BC7038865F5C4A4E0CC8FB9025FA9132E0  tests/support/checked_async_serial.rs
F816A5356ADEEF10437952C2CDB334548D94D55048990085107806769901F01C  tests/support/checked_async_serial_argument.rs
73F7F52C442A319032D43534F3F6494D0612339EAB42E4A737A95CD8396D3BBF  tests/support/typed_async_serial_argument.wang.txt (1247 B LF)
38027D51D69A5D05493627A0634DBEA52D6CD793C8F072D2373D3F4163EEC7DB  cargo.exe
3ECDF0AD6DE0C690AC650B98F67830316C8083E23DA4EB2A5A634630D635BFE5  wang_core-a52c2b17829db749.exe (27570176 B)
9BA12C3A84DB8CC89A74F4F81D7FA5C1BFAAAC546A10ED59AFF5E018F02FC44D  checked_async_child-839bfe4583850699.exe (6617600 B)
```

## SHA-256: local evidence, not shipped

```text
8F805920B559E840976CB19D30D11270EED0C0C792D03BB7F9BE0EA07BDB51AC  snapshot.json
6B5A58D9F52C4BA30E2400EB98C4BDC7C3E13F24F5C5200425CEFA6A481CC0BE  job.ps1
FEA12B22BC1CACF8A693490CA4BE8A0509337526B892A414C5D3A3BA0E6314D3  run.ps1
E3FF7C70F160B153C9A1493684EAE927D1F0C0AB4F86DE021E156EC1FB664B87  cargo.start.json
9403B4A808B46E4327A5F814E8E35F5AA2A97D6E02DBAD9C274C6BBE3440B056  cargo.out
A133D84A8F0E6F8430B8F9BFFE951E4287DCF08DB62C309FCE0D7B5426BDFB10  cargo.err
199ECB8B9DE788B783F5C36473357A2C41136FC5032A1C6ECD63FCCD3EA598DD  cargo.exit.json
ACAF00FADFE27D9D66CD5AF33FB6C1082C684BA75A1FAE449A6087560D11E3A5  cargo.json
```

## AOT inspection only

At the tested revision, `crates/wang-aot/src/typed_child/serial.rs:125–166`
checks the argument ID, i32 type and producer binding, not an identifier-only
shape. `typed_child/serial/lower.rs:346–351` calls `self.expr` once before
staging. `lib.rs:3271–3274` routes Match to `patterns.rs:71–167`, which
evaluates the subject once and lowers constant tests via branch blocks
(`patterns.rs:7–11,36–42`), joining only a matching result. No serial
Match-specific rejection was found in that path. This static observation
does not prove generated machine code, trap propagation or packaging.
