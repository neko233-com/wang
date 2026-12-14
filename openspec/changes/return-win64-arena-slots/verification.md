# R7 private Windows validation plan

These are required integration checks, not a recorded run. Use a fresh
Foshan workspace on Windows x64 with pwsh 7 and an initialized x64 MSVC
environment. Run processes under a private Windows Job with a deadline,
wait for owned handles on every exit and confirm zero surviving children.
No global build, public runtime, cross-platform or deployment gate here.

## Slot allocator control

From the repository root, with `$work` a fresh, absolute private output
directory, the compiler arguments are:

```powershell
cl.exe /nologo /O2 /W4 /TC crates/wang-aot/tests/fixtures/windows_arena_slots.c "/Fo$work/arena-slots.obj" "/Fe$work/arena-slots.exe" /link kernel32.lib
```

Execute that EXE once in its own job (10 s). Require exit zero, empty stderr,
and this one exact line:

```text
arena slots: alloc=1029 returned=1029 live=0 live_bytes=0 peak_bytes=1536 cycles=256
```

The standalone translation unit includes the actual ownership implementation.
The test adapters stand in for descriptor/ref storage and error reporting.
Only the slot path calls the tracked heap operations; a return is recorded
**after** a successful HeapFree for the same heap and a tracked live address.
At 31/32 live slots the array occupies 256 bytes, at 33/64 it occupies 512,
at 65 it occupies 1024. Replacement briefly overlaps 512 + 1024. The fixture
forces one allocation refusal at 33 and checks existing references before
retry. Five initial successful allocations include an independent frame.
Then 256 frames each take four allocations and alternate explicit and implicit
retirement. Each repetition must finish with zero outstanding arrays and no
increase in the peak. This measures requested bytes belonging to live backing
blocks, not committed heap pages, RSS, a reset of the ordinary allocator or
general-language support for copying local native references.

## First attempt and fixture correction

On Foshan, the initial MSVC invocation at `9ba5090` compiled the fixture
but interpreted the trailing kernel32.lib as another C input under /TC.
PID 11460 exited 2 (C1083). A separate x64 link of that same 33908-byte
object (PID 58152, exit 0) produced the first probe. The command above now
separates linker inputs with /link.

Probe PID 124852 exited 1 at line 133, with zero active job processes:
`arena check failed at 133: !live && !bytes && descriptors == 1`.
This was an erroneous descriptor expectation: the fixture counts the
ended frame descriptor AND the reference record. The corrected check
separates actual slot returns from these two records, verifies the empty
ended frame with owners=0 and refs=1, and still requires zero descriptors
after the final reference drop. No production source changed.

## Real executable control

Use the coordinated `tests/checked-arena-lifetimes.test.wang` from
`release-ended-vm-arena-storage` and the normal local CLI integration harness.
Refresh the private runtime-types object from this same source, no plugins,
no compiler override and no reused pre-change CLI. Require a real self-linked
Win64 PE, VM parity, exact stdout `checked local arena lifetimes passed`, no
stderr and exit zero. The fixture must include
`growing_inner_frame_does_not_release_outer_slots`. Record source/object/PE
identities and process retirement. This verifies the actual lowering and import
path, not allocator-level counts. Neither check replaces the other.
