# S3 private Win64 observer mechanism

## Integration on Foshan (private x64 only)

The original instructions below describe the unverified input lane.
The [integrated record](../check-serial-int32-children/verification.md)
identifies the exact tested sources, CLI, images, control outputs and
process Jobs. `4d3a332` produced the isolated runtime, forwarding
witness and stack shim. Its separate C-only `s3_lease.exe` was **not**
run: cl emitted C4026 because `main(void)` differed from the included
entry declaration. `d367170` changed only that test signature to
`fs_i32 main(fs_i32 argc, char **argv)`. Repeated only the final cl
command below with `/Fos3_lease_v2.obj /Fes3_lease_v2.exe` and reused the
other three objects byte for byte. No asset in the compiler was replaced.

The corrected probe ran all nine mechanism scenarios under its 10 s
Job, stdout `s3-lease-ok`, no stderr, exit 0, 333 ms. The actual
caller-paired witness PEs then passed all three real child cancellations
and stale-token checks, including terminal aggregation and cleanup.
The four ordinary paired images matched VM and source-only cold execution,
and the independent S2 single-site control retained its prior hash. The
old runtime refused the new references before producing an image.
These checks do not test native capacity or TLS exhaustion.

### SHA-256

| Artifact | SHA-256 |
| --- | --- |
| S2 runtime-fs | 3796256BB24E28FF51D5AA2F17052441CC1B032FE0C6B8D421B4D7A2B38EDB1C |
| S2 runtime-types | 2C6D46AA034ACF337625B9006596E8C292C17743191B5066A74C383C955B38B2 |
| S2 runtime-sync | 8908CF02FD30469ED2CCE4374DF2F60F76F67A7D1CD75E09217017E0A2CA9EA0 |
| S2 runtime-log | 37B878EEBB53CD8FAE01611EEC5AF4290210DB1DF7A4240CCB9C569418AF8E77 |
| s3_lease.exe | D04E964B439139673F5D8910038E66FE67BB07189AE6B433EFB7826E04605BAB |
| s3_lease_v2.exe | A61A79353DF7540EDD9572B8F6AA1125B3440CE21053197AB4D05070BBE33E43 |
| s3_lease_v2.obj | C8D719B6D05B7375C1C93E91422C6AA192FD6249DC5095FF8A82AEDE8892A3EC |
| s3_runtime.obj | FE9FB5F27E406C818B9C71E72E89264B7C5FE34F09BFDF0A93688173FF8A09D4 |
| s3_witness.obj | 5C69E635A403BC8F799BAEF66541E255995DD2E76F3BEB87F4A6086A806C27FE |
| s3_chkstk.obj | 108AC33C95125DD7F221EE5F1A485F7535349D5CA542C5049130668F1A2EF129 |
| ordinary/first_failed.obj | E1F65C4A3310D5F8040F4DD7154146D99B7A054415A68BE5C41D520F946421C2 |
| ordinary/middle_failed.obj | 43CA2AECE7980A1E4F3E553C0E84383B44FBF48353ECC943B2926B2B6C73B3C1 |
| ordinary/ready.obj | 54687F5031CF01BD980874322916E657CA06AB1DB3BA8D7D26BEF670A52FC770 |
| ordinary/second_failed.obj | 73CE486918C3CF1EFA0307F750A293DBA1B3F5B83D190FB1965F8DA612463875 |
| ordinary/single.obj | 69F5191B4B86670BBF20FAA53A46D99DB30AE168724B2EAB97E2B1C70E50F403 |
| witness/failed_then_cancelled.obj | E55CBCA71D9949452B433E7B6BA1ED5918DB929E8B8012F327EC48E43EFEC909 |
| witness/first_cancelled.obj | ED9CBECED15B33AF16D9EA6E584D0232BD0E4A200C687E83BF41E944BAB8EAB1 |
| witness/second_cancelled.obj | BE250A89243269EAD0832767A92C4F5124D830CDD04CB630CFF502A60BEBA22B |

---

## Original source-only Windows inputs (pre-integration)

Read-only contract: `e028afca04fc8dcaaa06521ff886bb8e996d5b9a` (document
only). Native source baseline: `01eca2b20b1d8f305503e06c7edc8956a8c1394f`.
The compiler-side test uses the checker fixture from `61c9cd4e`.
This lane adds no compiler asset. The gated image is **not** a replacement
for the default runtime. No C, Cargo, PE, cross-platform or capacity run is
claimed here.

### Inputs for the authorized Windows integration

Use an isolated x64 MSVC pwsh process in a fresh child of
`build/s3-pipeline`, pointed to by `WANG_S3_NATIVE_DIR`, and set `$aot`
to the absolute integrated checkout's `crates/wang-aot`. The three private
objects are separate inputs (link one runtime plus the stack shim, not both
runtimes). Do not install them, alter a shared object, or overwrite a cache.

~~~powershell
$c = '/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11'.Split(' ')
cl @c /c /DWANG_FREESTANDING=1 /DWANG_PRIVATE_SERIAL_I32_V1=1 "$aot/src/runtime.c" /Fos3_runtime.obj
if ($LASTEXITCODE) { throw 'S3 runtime compilation failed' }
cl @c /c "$aot/tests/fixtures/windows_serial_cancel.c" /Fos3_witness.obj
if ($LASTEXITCODE) { throw 'S3 witness compilation failed' }
ml64 /nologo /c /Fos3_chkstk.obj "$aot/src/chkstk.asm"
if ($LASTEXITCODE) { throw 'S3 stack assembly failed' }
cl @c /Fos3_lease.obj /Fes3_lease.exe "$aot/tests/fixtures/windows_serial_lease.c" /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
if ($LASTEXITCODE) { throw 'S3 C mechanism build failed' }
~~~

Run only after approval, from a private before-execution Job with an outer
10-second deadline and final process-tree cleanup even on assertion failure.
Record source, compiler, object and image hashes, stdout/stderr and exit codes;
check zero owned active processes. No process-name cleanup.

- **C mechanism only**: `s3_lease.exe` expects `s3-lease-ok`, exit 0.
  The real scheduler runs nine serial cases (full type replacement, sparse
  carry, four malformed drafts, missing consumption, parent cancellation
  immediately before/after the swap). API negatives use current addresses,
  never saved stale addresses. There must be no dormant index, live resume
  ticket, outstanding worker or leaf allocation. Existing registry handles
  remain. These controls do not prove Wang lowering or system exhaustion.
- **Generated witness only**: the emitter exports the exact checked
  `wang_s3_expected_thunk` address and a test-only `wang_s3_mode`. The
  witness expects `s3-serial-witness-ok` then two numbers on separate lines.
  Mode 1: seed 4, cancel leaf 1, 4/-74, parent Cancelled. Mode 2: seed 4,
  cancel leaf 2, 28/-66, parent Cancelled. Mode 3: seed 1, first leaf's
  normal division failure then cancel leaf 2, 3/-94, parent Failed, one real
  panic. Require a failed Join for all three. Both C fixtures report a failed
  invariant as exit 1000 plus its source line.
- **Independent integrated checks still required**: ordinary generated images,
  real VM/cold compare, old object refusal, S1/S2 controls. Any missing
  linked-capacity, TLS or platform evidence must be identified separately.
