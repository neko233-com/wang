# Optional framed Win64 stack carrier, SEH v1

Source-only and inactive. This is separate from the old-equivalent
`checked-root-stack-v1` carrier and its held validation recipe. It is
not a Cargo target, runtime selector, linker code change or asset.
Do not co-link these carriers or reuse the old object's approval receipt.
No native object, PE, unwind test or guard test has been built or run.

## Exact source contract

`scripts/native/checked-root-stack-seh-v1/stack_probe.rs` targets only
x86-64 Windows MSVC. The one emitted assembly block uses the two
existing public entry names. Neither entry is a Rust ABI function.
There is no call, CRT, language handler, chained frame or imported host.

| State | RSP and responsibilities |
| --- | --- |
| Entry at `__chkstk` | `E` points to the actual return address; `RAX` is the caller's pending allocation. |
| After the sole prolog instruction | `F = E - 16`; one v1 stack-allocation annotation covers the decrease. |
| Save/body | Save `RCX` at `F+8` and `RDX` at `F` in that order, the same addresses/order as the old pushes. No assumed caller home area. |
| Probe | Set base `S = F`; read eight bytes at `S-4096*k`, `k >= 1`, while the unsigned loop continues until the sample is at or below `S-RAX`. The first address, stride, stop rule and load width are unchanged. |
| Restore/return | Restore `RDX`, then `RCX`, before the `add rsp, 16; ret` epilog; the addition restores `E` and the return consumes only the caller's actual return slot. |
| `_chkstk` | Separate public code label after `.seh_endproc`; one direct tail jump to the framed start, no additional return address or change to `RSP`. |

The normal return preserves every general-purpose register other than
the architectural RSP/RIP changes of the call/return itself, and
does not touch vector or floating-point state. In particular RAX,
RCX, RDX, R10 and R11 retain their incoming values. The actual
size adjustment remains the caller's responsibility. Condition codes
are unspecified, as the loop already clobbered them in the legacy
helper. The new epilog does not promise the old last `cmp` flags.
The same probe address set does not imply identical exception PCs
or interruption timing; slot stores happen after a single allocation.

The body has no calls and uses ordinary unaligned-safe scalar stores,
not aligned vector accesses. The 16-byte frame preserves whatever
entry alignment the special caller supplies, without assuming E mod
16. Microsoft documents an alignment exception for
[frame functions with no nested calls](https://learn.microsoft.com/en-us/cpp/build/stack-usage).
If a future source change introduces any call, this argument no longer
applies. No volatile register is described as an unwind-saved nonvolatile
register. The private slots are only for ordinary argument preservation.

## Unwind intent and checks before any link

Use `.seh_proc`, `.seh_stackalloc 16`, `.seh_endprologue` immediately
after the one allocation, and `.seh_endproc` after `ret`. These are
assembler directives, not hand-emitted runtime-function bytes. The
plain frame explicitly describes the allocation in the v1 form; do
not spell `.seh_unwindversion 1`: LLVM 21's
[unwind-version switch](https://github.com/llvm/llvm-project/blob/llvmorg-21.1.8/llvm/lib/MC/MCStreamer.cpp#L958-L972)
rejects that spelling, and its
[ordinary frame default](https://github.com/llvm/llvm-project/blob/llvmorg-21.1.8/llvm/include/llvm/MC/MCWinEH.h#L37-L55)
is v1. The **encoded v1 result** is a mandatory future check, not
an assertion about unexamined compiler output.

- At the allocation instruction's first byte no stack operation ran:
  a prolog unwind must not add 16 to E. The one unwind code's offset
  must equal the end of the actual `sub`; no saved slot or store
  is described as a separate stack action.
- At the stores, loop and restores, the allocation is complete even
  if a private slot has not yet been stored. Unwind returns from E,
  not from the currently occupied F. It need not restore volatile
  argument values. Before epilog `add`, RSP is F; at `ret`, RSP is E.
  A metadata-based unwind from the body and epilog simulation must both
  recover the caller's saved RIP and final RSP E+8.
- The `_chkstk` tail jump lives outside the frame's exclusive end.
  Its instruction leaves E intact, so a lookup at that separate
  label must not use the body's allocation record. After the jump,
  the PC is in the same described body as a direct entry.

Later require a newly authenticated standard AMD64 stack-only COFF:
one read-only `.pdata` record of three 32-bit RVAs, with local
`ADDR32NB` relocations at offsets 0, 4, 8 to the body start, exclusive
end and DWORD-aligned `.xdata` record. Confirm actual bytes map the
start to the real `sub`, exclude the alias from the body interval,
and point to a v1 no-handler/no-chain record with frame register/offset
zero, one `UWOP_ALLOC_SMALL` for 16 bytes (OpInfo 1) and code offset
at the end of the real allocation. The epilog is a legal v1 sequence
and carries no separate v2 epilog description. Reject unexpected
unwind records, other relocation forms, directives, unknown
metadata, extra public definitions or undefined dependencies.
The old stack-only validator intentionally rejects unwind sections;
do not broaden it in place. Preserve both sources/recipes separately.

## Later gated evidence, not authorized here

First pin the framed source, actual compiler/driver/target libraries
and a distinct direct `--emit=obj` recipe in a new private bank. If
object emission is approved, authenticate the raw untouched `.pdata`,
`.xdata`, text, role identities and retained metadata independently.
Any eventual reproducibility check uses distinct neutral roots, full
raw equality and fail-closed structural privacy with no metadata
scrub or reuse of an old role/approval. None of these checks approves
ENTRY, provisioning, distribution or default activation.

Then use a separately approved verification-only PE host that actually
references both labels. Verify the final PE exception directory
contains the sorted, nonoverlapping body range and decoded allocation
described above; the alias stays outside that range. Read actual
linked instruction boundaries before choosing lookup/unwind PCs.
With real [RtlLookupFunctionEntry](https://learn.microsoft.com/en-us/windows/win32/api/winnt/nf-winnt-rtllookupfunctionentry)
and [RtlVirtualUnwind](https://learn.microsoft.com/en-us/windows/win32/api/winnt/nf-winnt-rtlvirtualunwind),
use controlled mapped frame contexts for the allocation instruction,
first store, probe, restore, epilog start and `ret`. Require the
actual caller RIP and E+8 back. Confirm the alias has no allocation
record and its jump reaches the authenticated framed start. Do not
deliberately cause an AV, exhaust a stack, add a fake host import,
or enlarge the shipping checked import allowlist to make a test pass.

Separately, for each entry, use a fresh owned stack with independently
observed reserve, commit, page size and `PAGE_GUARD` before the call.
Choose small bounded requests that really cross the existing guard
(a page multiple and a multi-page nonmultiple), and observe old guard
readable/committed and new guard below the probed range, plus preserved
registers and the exact caller subtract/restore and normal return.
Do not pre-touch the requested pages or count exit alone as a guard
or unwind proof. Bound the actual proof PE with an owned Windows Job.
Microsoft describes [v1 exception tables and epilog simulation](https://learn.microsoft.com/en-us/cpp/build/exception-handling-x64)
separately from ordinary guard behavior.
