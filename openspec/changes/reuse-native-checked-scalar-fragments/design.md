## Context

The Windows x64 MSVC native self-linker caches a complete COFF object only
after loading, authorization and checking. A changed source makes that
object miss even when a closed function in another module is unchanged.

## Goals / Non-Goals

Skip only the backend machine-code emission of an eligible unchanged
function on a whole-object miss. Still build current declarations and
metadata and link the full PE. Preserve baseline unwind emission. This
does not cache a module checker, whole executable or upstream producer;
other lanes, native unwind generation, and Linux qualification are out.

## Decisions

Use a separate bounded, user-scoped authenticated bank under the
ordinary private cache. Retain the exact old object-cache key. Reject
unavailable/oversized/malformed records without substituting stale code.
Bind the compiler executable, verifier-enabled target/ISA/ABI, exact selected
root/profile/policy/config, source module bytes, and canonical current
one-block checked Int64 lowering. Reverify the lowered function before
inserting any cached code.

Only the stock fixed RBP prologue/epilogue, two exact backend frame records
and no additional frame allocation, slots, calls, traps, relocations or
probes may be retained. The ordinary ObjectModule's existing unwind
serialization policy is unchanged. Record only after an ordinary link.

## Risks / Trade-offs

On a whole-object miss the checker, lowering and linker still run; a
function cache miss simply uses standard emission. A cooperating private
store does not protect against an arbitrary same-user process. Fixed
capacities bound additional disk usage. The measured fixture used actual
Cranelift and the native linker with TestIdentity, not production DPAPI,
the stock CLI launch, execution of the PE, or a throughput benchmark.
