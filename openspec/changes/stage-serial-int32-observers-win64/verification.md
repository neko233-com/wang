# Private S3 Windows inputs, not execution evidence

Read-only contract: `e028afca04fc8dcaaa06521ff886bb8e996d5b9a` (document
only). Native source baseline: `01eca2b20b1d8f305503e06c7edc8956a8c1394f`.
The compiler-side test uses the checker fixture from `61c9cd4e`.
This lane adds no compiler asset. The gated image is **not** a replacement
for the default runtime. No C, Cargo, PE, cross-platform or capacity run is
claimed here.

## Inputs for the authorized Windows integration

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
