# W3b.1 + W3b.2 private receipt: Win64 test binary only

Foshan x64 MSVC, 2026-12-15 07:34 UTC+08. **10 passed, 0 failed,
0 ignored, 36 filtered out.** The private reducer and the transport probes
were exercised separately in one test binary. No generated Wang test PE,
native producer, wire decoder, public CLI path, default switch or mixed
runtime compatibility was exercised. The fixed child bootstrap is only an
adapter for this Rust self-test.

## Pins and invocation

| Reference | Git object |
| --- | --- |
| Base | `5f5121385d26eddd5908eb84726c5495ac0daefa` |
| Reducer | `3191614a1bd76a3a5ee1ae2997cc34dff6d3fa26` |
| Tested private head | `e78aa7d2f1c13a608177943a2ca90e1fdcb4af47` |
| Tested tree | `7e8c6dc5c49029f1a6e8b75959957ef120ddb11b` |

A fresh private target, dev/test debug info off, incremental compilation
off and no optional Wang, rustflags or wrapper overrides:

```pwsh
cargo test --locked --offline -j2 -p wang-cli --bin wang -- --test-threads=1 --nocapture native_test::receipt:: --skip w3b_control_child
```

- First launch, local evidence `w3b12-cli-e78aa7d`: the wrapper left
  `CARGO_BUILD_BUILD_DIR` present but empty. Cargo exited 101 in 155 ms
  before creating the target or compiling any test. No tests ran. Both
  observed outer Job counts were zero. Its logs remain separate.
- Corrected launch, `w3b12-cli-e78aa7d-r2`: remove optional environment
  overrides only when present in the process and confirm absence. Same
  command, source, Cargo image and object hashes. BeforeExecution Job,
  480 s limit; PID 17552 exited 0 at 109835 ms, total 109872 ms. Natural
  reap, no stream or execution timeout, no forced stop; Active=0 both
  before cleanup and after. The test runner reported 0.18 s. Build output
  included 3 wang-core and 8 wang-aot warnings.
- The tracked FS and three missing companions copied into this detached
  tree before the first launch matched the [canonical four Windows
  objects](../lower-win64-text-stderr/verification.md). No regeneration.
  Both trees yielded the same six-input marker
  `wang_types_input_v1_e9237c1b9292ba6d7c55f1a2a40dd76b68bd83394528ce53e045aa04beca1e3e`.
  The generated asset table references those four inputs. This is a build
  input check, not a claim that the test binary ran native code from them.

## What the successful assertions establish

- Seven typed model tests used a healthy in-memory Wang selection and
  simulated lifecycle facts. The tests distinguish selected, opened and
  committed; admission refusal, deadline failure and full completion;
  preserved first diagnostic, unrun versus unknown, identity and ordering
  mismatches, process cleanup versus domain settlement. Stdout and exit
  86 alone cannot authorize a receipt.
- Three supervisor tests issued five fixed self-child launches with a
  6 s execution limit and 2 s cleanup limit each. The same Rust test
  binary was used, not a Wang test runner. Four children completed with
  exit 0. The normal probe checked a fragmented 16-byte record. Three
  parent-side constraints (byte capacity, fragment budget, expected
  length) refused that same healthy payload while retaining both 32 KiB
  output regions and their tails. The fifth child entered its Job but
  was refused before resume, then reaped with exit 1 and empty streams.
- For each launch, the tests checked admission, three distinct EOFs,
  root status, expected issue list and final Active=0. These are **inner
  assertions**, not independently logged per-child PIDs, raw dumps or
  timelines. Only the outer Job and its raw Cargo streams were captured
  separately. The ignored child function was excluded from parent
  discovery and named explicitly by the internal adapter.

## SHA-256 evidence

Under the r2 target, the actual test image and matching dependency file
are in `debug/build/wang-cli/a7401468ff35110a/out/`, not the build script
directory. The dependency file includes the reducer, transport probes,
Windows supervisor and control adapter. The snapshot records source byte
hashes, six marker inputs, all four object hashes, test names and flags;
the Git blob listing covers the whole tested tree.

```text
0409591BFF8578B1C4530870520164AFED6241B2EF879C309DAF1BC3892294DE  wang-a7401468ff35110a.exe (30345216 B)
93720EA6803EE6E8278606D2688E20435BE86890A39F29080492D26E821ADB26  wang-a7401468ff35110a.d (2597 B)
38027D51D69A5D05493627A0634DBEA52D6CD793C8F072D2373D3F4163EEC7DB  cargo.exe
F2CCFF9EC2E9AC1B83A131BC91E5454E1C52B352C06E7E2AF329C800D4623F01  wang_aot_assets.rs
9D831D343AE0165336395AD57C10996457406B8C9D4E10BB28AE68AE6A0424BA  both/source-blobs.txt
33C55409F87CB7A741DD78107220D3C8BA6998EBA079EEF43FB9399C857AF889  first/snapshot.json
C94DFF2C99AA7AC2B479DA08E484C58059E65640A04002A99387D96DF8A91310  first/cargo.json
E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855  first/cargo.out
8010D54C6DAB87386EAEF3C1026676F3B68AAAAD0326CF8B53A9FDA5C900E23C  first/cargo.err
473B63FD536483A04A5D7FDBA9F13E821BCE38C0C390A07DD98F2FF5A3F9442C  r2/snapshot.json
E6140E9CB00CA93B377610425BAA8D200D0A0B3E0757F12152B2034DF600C8FA  r2/job.ps1
4125D4BC718EEB7E94745B58FE424D833D8291E3D8CF1C6AFB442E177E37243D  r2/run.ps1
F3C19BAC75BAE5B93E24D364B2EE791FA21D65526A6AC18E58C6706FE2B76DFD  r2/cargo.start.json
566EB4DBA156B9EE9BB62F864433F7D9CE245D8D9FADCF83E196255B0929C299  r2/cargo.exit.json
24CFC3B6B47288A2BE15CE10CCC1AE65C4A02B05A9065CD941A27F40D314975B  r2/cargo.json
27D800796299E64BB1673BABD664D56BD89C2E7AE9EA2C2F4EA38ECE08FB3F14  r2/cargo.out
96007C59DB0C6AF711626439063CECA259918E252A71773954E63FDB6C4FCB68  r2/cargo.err
```
