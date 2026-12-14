# S3: two serial int32 child deliveries, private Windows x64 evidence

Foshan, detached aggregate `4e4a2a37e3e28d2a83b67d28e00ddc7cc761b8bd`,
tree `af6d1c67f657600c398eb2c46cb9eb5cb90a2e9f`, based on
[S2](../check-int32-child-liveness/verification.md). The
[contract](../../../docs/ordinary-async-two-child-proposal.md) matches
the file in `e028afca`. This is not a default compiler or a production gate.

## Scope and evidence chain

- `4d3a332` combined frontend through `c48ae8b`, VM `3125ee3`, AOT
  `bdbec2b` and private runtime `041a6b7`. The first MSVC build exited 0
  but warned C4026 about the C-only fixture's entry. That image was not run.
  `d367170` matched the real runtime signature and rebuilt only the probe.
  The [native log](../stage-serial-int32-observers-win64/verification.md)
  records the object boundary and mechanism checks.
- The first checker build exited 101 (E0308 at `ir/resumable.rs:706`)
  before any Rust test ran. In `4e4a2a3` the rejected-transfer error was
  converted from `&str` to `String` like its neighbours. No proof condition
  or expected result changed. Retried that one command, then ran the
  remaining groups once. Cargo still reports warnings, including unused
  `Invocation.stop` in the experimental Win64 lowering.
- Only builds set `WANG_P01_TYPED_ASYNC=1`; `WANG_AOT_CC` was unset.
  Used one private target, offline and locked, two jobs, no other Cargo
  roots observed at each admission. The four relevant LF fixture bytes
  matched their exact Git blobs. No other suite or platform ran.

Use `cargo test --locked --offline -j 2` with these selectors:

- `-p wang-core --test checked_async_child -- --test-threads=1 structured_child_live_ serial::`:
  13/13 (7 new + 6 single-site controls). Includes cold reproof, definition
  identity at equal masks and diagnostic-only unsupported shapes.
- `-p wang-core --lib -- --ignored --test-threads=1 p01_pipeline_ p01_serial_`:
  9/9 (4 new + 5 single-site controls). The new tests exercise 13 real
  one-worker schedules and one two-worker publication barrier. Checked
  ten-slot and sparse transfers, same-leaf calls, one parent ticket, real
  terminal pins, a late first registration that cannot unlink the second,
  and parent cancellation on both sides of the swap. In the capacity case
  255 real VM reservations plus the parent forced a real failed second
  child, output 28 then -166. All reservations were released.
- In the two-worker case, worker A enqueued PC1 after the first child's
  actual divide failure, but did not yet return its parent ticket. Worker B
  committed a second child with both tickets outstanding, ran to the end,
  and could not publish the parent. Releasing A merged the late Failed
  and drained all work. The probe paused one exact registration only.
- `-p wang-aot --lib linker::typed_pipeline::serial::s3_serial_ -- --ignored --test-threads=1`:
  3/3. S2's unchanged embedded runtime rejected the V1 references before
  generating an image. The successful S3 PEs use the matched private COFF
  pair, not the default `wang build` chain.

## Actual execution

Built the opt-in CLI once with
`cargo build --locked --offline -j 2 -p wang-cli --bin wang`.
For each source also emitted by the PE test, ran `wang run <file>`,
then `wang build-lib <file> -o <cold>/<name>.wanglib`. Verified the
one-file ABI 3 payload against that exact LF source, moved the source
and sidecar out of the way, and ran `wang run <archive>` in a directory
containing only that archive. Ran each separate PE. Each cell lists
stdout lines; all these processes exited 0, with real Join/status assertions.

| Case | Source VM | Cold VM | Private Win64 PE | Parent |
| --- | --- | --- | --- | --- |
| ready | 28, 46 | 28, 46 | 28, 46 | Completed |
| first_failed | 3, -57 | 3, -57 | 3, -57 | Failed |
| second_failed | 7, -185 | 7, -185 | 7, -185 | Failed |
| middle_failed | 28 | 28 | 28 | Failed |

Each failed program emitted exactly one `wang: task panic: division by zero`.
Each cold invocation also emitted the expected single install line. No
second child was registered by the middle fault in the VM probe. The
unchanged single-site control returned 60; both object and PE match S2.

Three independent test-only PE witnesses emitted `s3-serial-witness-ok`
before their numbers. Real cancellation of child 1 produced 4, -74;
child 2 produced 28, -66. Both parents were Cancelled. Child 1 division
failure followed by child 2 cancellation produced 3, -94, retained Failed
and emitted precisely one division diagnostic. These are controlled events,
not a new way for a Wang caller to reach private child handles.

The untouched S2 enabled CLI read the same ABI 3 ready package but rejected
`scale(d)` at `ready.wang:25:18`: `E_ASYNC_UNPROVEN`, "only int32 and
bool locals are available at this step". Exit 1, empty stdout, no install
line. This is a checked-source refusal, not an ABI version mismatch.

## Boundaries

All 29 process roots entered separate Windows Jobs before execution,
including the two first attempts and the historical refusal. Limits:
60 s for each private compiler invocation, 10 s C probe, 155 s per
Cargo command, 15 s per CLI or PE, 5 s stream/cleanup waits. Six build
roots (two MSVC groups, then checker retry, VM, AOT, CLI) each retained
one compiler auxiliary after root exit, closed streams and a 1.8 s
grace period. Only the associated Jobs were stopped. Every root exited
and every Job was verified empty. No application left a descendant.

Not verified: same-source default-off rejection, native linked capacity
exhaustion or TLS exhaustion, a public default serial launcher, arbitrary
state graphs, cross-await ownership, W3 or a production cutover.

## SHA-256

The standalone C images and runtime/object inputs are in the linked
native log. Output digests use LF line endings.

| Artifact | SHA-256 |
| --- | --- |
| enabled-s3-wang.exe | 1D3CF8A7F570F0EDC9A50E202780B4FE995599AE1F4D93700A18423B6B28ACE6 |
| S2 reader | B787D3CE0ACEA8670E2504BF016F9A3F9E4F7FB71D172E14FF174562B14F86DF |
| ordinary/first_failed.exe | 8D1DEA721C5B78C5FCEEEE4C0A7DD1576AACF7E8ED457452332DE9DB6FDBB2A8 |
| ordinary/first_failed.wang | FEFB3EC64D9598A19A51D8B7E3683A71AB9D5992AD52354B08344F3F5C096184 |
| ordinary/middle_failed.exe | 68C337BCFA035F5A46F66F621DA50187E3D2E774DFBF78A80B087E0C898F48FB |
| ordinary/middle_failed.wang | D62A97D9AEE830E57A1CE3635C0C1BBB829CB1E67D6249A49E50CB672CAA2BB8 |
| ordinary/ready.exe | 05B70973E8B698B0967F0E8E419BBD5420EEF8C3AB5414F443566304A8EA5DD1 |
| ordinary/ready.wang | F435BA28357E85791A816FCC0BD73FB88616DDC005DDD0F1A00F8528B4FA9D4D |
| ordinary/second_failed.exe | 75764EEB402ECE8768879497289F2AC95069713176E4718EF5B008063B817008 |
| ordinary/second_failed.wang | 4D9E22E9253F8FFA1AA13A49F17B3DD2D53EAE184F4A266CF36A6DF616974D8B |
| ordinary/single.exe | FB7EDE5F098EDBB98390A7E126923AAE098C3F2DF963AD6A9E1B9BC2746234C5 |
| ordinary/single.wang | 1458A5362E40E1EF798F216ECA8D905502FA5D1B20B47AF0B70019CDA0FFD078 |
| witness/failed_then_cancelled.exe | 056E808E2727ED8DF50DCBF30B1F34BD3B52E4D23EFEBA6FE8A8A424BFC9DC9E |
| witness/failed_then_cancelled.wang | FEFB3EC64D9598A19A51D8B7E3683A71AB9D5992AD52354B08344F3F5C096184 |
| witness/first_cancelled.exe | 75BEC493130FC59827B303AC3ADF99F48EFEA78B0CCC56C82EF8B66D88DD0AEC |
| witness/first_cancelled.wang | 582C06B6AEB5A1B396CC832C9D3AC91D6C030F922F337EE41FEFF786015BB5BB |
| witness/second_cancelled.exe | E98B877EE005DB9A62E15395425E649F40CB9A78A6FA7070A6EA48E6C8D6A18B |
| witness/second_cancelled.wang | 582C06B6AEB5A1B396CC832C9D3AC91D6C030F922F337EE41FEFF786015BB5BB |
| ready.wanglib | AFEB65DC8DE24B1D9F8485FE7CA792BD2AAA37E81B98571DB2C8EAA61ECC1B9D |
| ready.stdout | A68B921357DDB1BDAC2761738AAF17F73A554BDDE9CDA4DA7057990AD779DCC4 |
| first_failed.wanglib | B2F1F6E6EC2A68CC32340205A1348F774794A332B65FDA3A2FFF5DFB682AA94C |
| first_failed.stdout | A764D24664D590E41E05CC38B0D227B2E16437BB6E66C363138238724BB8213F |
| second_failed.wanglib | 5DCAA8F0D1DEC172CEB0AC1D5A256255E002D79B5817F247D5D5AE8DF1416C64 |
| second_failed.stdout | 17610DEEC6B711DFA5A1014CCF1575F5E847331AA15E44ED2F8C7C8DF9AFA9B5 |
| middle_failed.wanglib | 1A54A03C7DB50BB9AB48F6E85B31F222695561CD52AB8B1EB70509C2FBB74FDB |
| middle_failed.stdout | 9961D158A7E0E2F990765971A9E490AF826C0743B7D603020F34CC8944319FCB |
| jobs.log | D0957FC0117E38A60CC6FCAEB04F704170B9ADDDC596B3FC6B1EAE0BC09642A1 |
| compiler-cleanup.log | F13BCBDDB2C181A39819406744D0102B4681F2D082553FB29A1BC03AE5BAB99D |
| cl-objects.out | 7EF99D94DB4D4686DE77D7F1F30079E55A3566165DF2968B3ED3FE3089739CDB |
| checker.err | 4DA61029E728A4CA9DEC4F043B529975E827BD07ED17499D4959EBF49E9EA112 |
| checker-v3.out | 479FE5E563EEB34FC193A41AB2E1E04B94DDC26252C9F1D7BFD0AEB1133BA50F |
| vm.out | EDF9A78DB47C366C8CADE95E6C45A8B02F6E1835E4D2CBDB6AE3F104FA3BC792 |
| native.out | 2EFD5492103FB0D08ED8DB24D4D17B49420C6809F11B927BF6E33653906C2394 |
| old-s2-reproof.err | 0182B238F10FB033AC5531B76158D0852B6D074F717B41A1406AE9A8B8102F3D |
