# S3 private Win64 capacity input (unexecuted)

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
