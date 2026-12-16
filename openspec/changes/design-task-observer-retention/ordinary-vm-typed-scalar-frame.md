# Owned checked non-adjacent typed scalar frame

On stock fresh Win64 source, the existing checker can already admit a typed
launch and await with intervening statements. The default VM can now detach one
such linearly checked frame from the interpreter: launch the checked Int32 worker
with an exact literal argument, bind one distinct immutable Int32 literal, await
the original typed result into a distinct binding, and return carry plus result
using the shared checked Int32 arithmetic operation. The original owner, module,
Arc generation, checked expression ids, PC and slot roles are proved before
any effect and rebound before resume. The exact owned carry is one Int32; no
dynamic Wang value, host access, VM, stack or file descriptor travels through
the wait. The still-synchronous *process root*, not a worker, waits on the
original completion subscription. A packet binds only after physical worker
body/pending retirement, without permitting a repeat observation.

This path first uses the same fresh-source loader and entry eligibility checks,
then transfers only the authenticated close ledger, exact offer reservation and
single worker pool. It drops its VM before offering work. On error it closes
the scope under the existing bounded drain and ordinary physical join policy;
stock CLI retains the owner for the existing fatal terminal callback if that
drain cannot prove retirement. A refused queue offers no observation. Source
shapes outside this exact plan retain their previous stock semantics, with no
fallback after this route commits to an offer.

The exact frame is not a generic typed scheduler API or continuation with
arbitrary loads, branches, methods, typed structures, native stack transforms,
or a public C/Embed/PE ABI. Native non-adjacent typed lowering remains out of
scope. No runtime or build result is claimed here.
