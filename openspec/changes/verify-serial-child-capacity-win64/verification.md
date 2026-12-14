# S3 private Win64 capacity: C mechanism verified

## One bounded run on Foshan

Tested exact source `4bc70d898ce3565ecd529d93912c28c79b68ec0b` on
2026-12-15 06:42 (UTC+08). x64 MSVC 19.44.35228.0, link 14.44.35228.0,
Windows SDK 10.0.26100.0, pwsh 7.7.0. Compiled once; ran one new C-only
image, with no Cargo, compiler asset replacement or reused control image.
Both Jobs used suspended enrollment and verified membership before resume.

| Stage | PID | Budget | Root elapsed | Exit | Active before / after cleanup |
| --- | ---: | ---: | ---: | ---: | ---: |
| MSVC build | 47172 | 60 s | 800 ms | 0 | 1 / 0 |
| C probe | 82412 | 10 s | 148 ms | 0 | 0 / 0 |

The compiler printed only the source filename and no warnings. One remaining
build helper after stream closure and 500 ms grace was stopped inside that
build Job. Both roots exited, both Jobs were confirmed empty. Probe stdout
was exactly `s3-capacity-ok\n`; both stderr streams were empty.

The assertions in this source established all four checkpoints below.
After the first child delivered Ready(28), a second, already linked child
could not obtain a worker. PC2 consumed its real Failed delivery with one
remaining observer pin. The parent completed as Failed, not Cancelled;
there was no producer callback at PC -2. All 255 waiting frames were
cancelled and released individually before signalling the ordinary target.
No scheduler counter, committed slot or terminal result was assigned by
the probe. This does not establish Wang-level output under native saturation.

| Input or artifact | SHA-256 |
| --- | --- |
| Fixture C (LF) | 873AD520010034455CED9024C8A6296202078082DA481174E0B132FEE416DD1C |
| cl.exe | 88C8344236A27A6E727E0A8EDC49AAA2690BDC7A9464B9D18CC7ABE70A9F1C0D |
| link.exe | CA11E6C45DEBD34BF652DFE984C5360A531A005ED78BF72852330C9C2590CF0D |
| Private C object | 3D4F03C9D75912A598A4A1A8A326EB8FEA341F9C7AF7DB805B08A108B87445C5 |
| Private C image | 55D10C0E5FFC8AFBA248E1728370A52C38836C9C1380DA7B4127927349BEC445 |

## Procedure and assertion boundaries

Base `dad59596171b35142d6e4d259b1a6d96e7913eb6`. No production object is
created or replaced. After authorization use x64 MSVC in a fresh private
directory, with `$aot` set to the absolute integrated `crates/wang-aot` path:

~~~powershell
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 /Fos3_capacity.obj /Fes3_capacity.exe "$aot/tests/fixtures/windows_serial_capacity.c" /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
if ($LASTEXITCODE) { throw 'Private capacity probe compilation failed' }
~~~

Use bounded build tooling; reject new compiler warnings. Run only
`s3_capacity.exe` in a new before-execution Windows Job (10 s hard limit,
finally close and wait for the owned tree, verify zero active processes).
The target and PC1 wait at most 5 s and 3 s respectively. Main waits at
most 2 s to see PC1, then at most 1.5 s per terminal poll before joining
already-finished tasks. Failure exits the isolated probe with code 1000
plus its source line. Record source, compiler and artifact hashes, PID,
exit, stdout and stderr. Expected: exit 0, `s3-capacity-ok`, empty stderr.

| Checkpoint | Dormant | Live resumes | Pending tickets |
| --- | ---: | ---: | ---: |
| PC1 paused, reservations linked | 255 | 256 | 257 |
| Parent Failed, no cancellation | 255 | 255 | 256 |
| All reservations retired, target closed gate | 0 | 0 | 1 |
| Independent target released and completed | 0 | 0 | 0 |

Expected worker ID increments: five (PC0, leaf one, PC1, ordinary target,
PC2); no worker for the rejected leaf or dormant reservations. The 257
completed registry handles are not active workers. This is not a general
memory, real Wang output, production PE or TLS/OS exhaustion claim.
