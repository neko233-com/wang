# S2: read-only child locals, private Windows x64 evidence

Tested aggregate `9e994ef3b3adbd490c98337b78e4896e85b2e2b7`, based on
[S1](../check-single-child-dataflow/verification.md). On Foshan the fresh
checkout used CRLF; the private LF normalization triggered a Git status
preflight stop **before** compilation. The unfiltered bytes of all three
inputs matched their Git blobs; refreshing only their private index entries
cleared it. No source or assertion changed as a result.

## Isolated build

Only the compilation steps set `WANG_P01_TYPED_ASYNC=1`. `WANG_AOT_CC`
was unset. The four runtime assets and the two test objects were unchanged
and matched the S1 receipt by SHA-256. Place only the two witness objects
in a fresh, exclusive child of `build/s2-pipeline` named by
`WANG_S2_NATIVE_DIR`; they are never installed as runtime assets.

Use `cargo test --locked --offline -j 2` with the following selectors:
- `-p wang-core --test checked_async_child -- --test-threads=1`: 14/14.
  This includes the source/cache trace, repeated and reverse use order,
  the diagnostic-only eleventh use and independent cold loads.
- `-p wang-core --lib p01_pipeline_ -- --ignored --test-threads=1`: 5/5.
  The queue checks ordered live values, identity of the original parent
  ticket, tag/width and presence boundaries on copies and one observable delivery.
  With 255 real frame reservations and a single worker, the last available
  slot held the consumer. The rejected child published genuine Failed
  before registration. Its observer sent 4 and the parent remained failed.
  The harness released every reserved frame. A separate probe split PC0
  from registration and completed three real producers first: only the
  original waiting parent received its result; a different parent's target
  and a cancelled waiter were both refused. Staged cancellation, cancellation
  before queued PC1 consumption, actual child cancellation and arithmetic
  failure before/after admission were checked without injecting a delivery.
- `-p wang-aot --lib linker::typed_pipeline::live::s2_pipeline_ -- --ignored --test-threads=1`:
  4/4. The lowering test checks publication, canonical word guards, and
  clearing via the actual release **emitter**. This is an IR inspection,
  not a native memory observation. The other tests check rebinding and
  generate default and independently instrumented PE files.

Build `cargo build --locked --offline -j 2 -p wang-cli --bin wang` once.
Unset build-only variables before the execution phase.

## Actual entry points

Run each LF source from `ordinary` with `wang run <case>.wang` and build
`wang build-lib <case>.wang -o cold/<case>.wanglib`. Require ABI 3, the
one named entry with exact source bytes, and a fresh directory for each
case. Move both loose source and sidecar out, check the pack is alone and
invoke `wang run <case>.wanglib` from that directory.
Run the corresponding ordinary self-linked PE. All exit 0:

| case | source VM | cold VM | ordinary PE |
| --- | --- | --- | --- |
| mixed (ten live) | 60 | 60 | 60 |
| sparse (one of thirteen) | 44 | 44 | 44 |
| failed (seed 1) | -20 | -20 | -20 |

Each result is a single line. Only failed emits one
`wang: task panic: division by zero`; main checks failed, not cancelled.
Each cold invocation also emits its one install line. The zero-slot S1 PE
returned 15. The isolated forwarding witness used the real owned child's
cancellation API; exit 0, stdout `s1-child-cancel-ok\n16\n`, empty stderr.
This is not a public Wang operation for cancelling a private child.

The unmodified S1 compiler read the same mixed pack header (ABI 3) but
failed source reproof with `E_ASYNC_UNPROVEN` on `bias`, mixed.wang:25:52,
exit 1, empty stdout and no install line. This was a lexical proof
rejection, **not** an ABI version mismatch.

All 19 test, build and execution processes were enrolled in separate
kill-on-close Windows Jobs before resume. Limits: 155 s per Cargo command,
15 s per CLI/image invocation including packaging, 5 s for stream drain
and cleanup. The four Cargo roots exited with their streams closed but
each retained one compiler auxiliary after 1.8 s. Only the owned Jobs
were stopped; all 19 roots exited and their Jobs were verified empty.
No Wang program left descendants. No tests needed a rerun.

No production activation, same-source disabled build, W3 packet experiment,
unrelated Unit rerun, full gate or other platform is claimed.

## SHA-256

| Artifact | SHA-256 |
| --- | --- |
| typed_async_live.wang.txt LF | 1458A5362E40E1EF798F216ECA8D905502FA5D1B20B47AF0B70019CDA0FFD078 |
| typed_async_sparse.wang.txt LF | B9E2FE0F224BFB9CA0363E79E71A37E4AB4648255F3C813402DF5BFB49D945B7 |
| S2 enabled CLI | B787D3CE0ACEA8670E2504BF016F9A3F9E4F7FB71D172E14FF174562B14F86DF |
| S1 enabled reader | 8E2D48622D832CEC8E24CFC68F387441996B169C608043E7290D02CFD27376F9 |
| mixed.wanglib | 9DFF90A79A939DA6BCBC817BBCFC1D8A1DD4F9647826D3F1A6C70B0245C8E836 |
| sparse.wanglib | 34E50936969ED308FF36260DD32EA26DEDB21A64787AC167828AA467F77C70AE |
| failed.wanglib | 79DEDAD725F4FDEDA942BD610DF222CC1F912A7AB3A35E4151C25E42610270D5 |
| mixed.exe | FB7EDE5F098EDBB98390A7E126923AAE098C3F2DF963AD6A9E1B9BC2746234C5 |
| sparse.exe | 6ECBC3E0A01EC67BD163BA26F748E9AEEE751FE553C975B7BFF890DEC12FA095 |
| failed.exe | AFC1079DE8887C4A1B7D2E589DA7D5EF532147194BB51D00F2682BE6652B98CF |
| zero.exe | 85B844BDED6A798F2A7BCFD726F3218C990F7103F3C14C9C41DD625C2C32EFC5 |
| cancel.exe | 96BAF6393D8514D99037BA27616504531FD664BEAB88CCD29C449CE0AAFB2447 |
| mixed.obj | 69F5191B4B86670BBF20FAA53A46D99DB30AE168724B2EAB97E2B1C70E50F403 |
| sparse.obj | 2BF1DB1F2194D2722DBC26D7C17F0D43A95FE8FCD480D4DE6882DC9B55E3987A |
| failed.obj | 3B98C16364C2EAA9E03A874BA175188909536A24D1F2D2AC1FDC80A394A7C5D9 |
| zero.obj | 15AE6FBEE76035EAC4E1BB8604C465856CD233F44C087E29605E5DD498330D94 |
| cancel.obj | 584DD4EBDF28FBEA1D2F969EB9F10DD1AC400605E31F4E47348F824724F679E5 |
| s1_cancel.obj | BB043EA15A2AD3EB42D8E1EF8A63A10EEEFD2654B3FDCC97539D06861CC3122F |
| s1_chkstk.obj | 9DEF72ED82F181D85D2F0A63A6ABA292F4A985A9BDD9BF2DA75560DF8C03A34B |
