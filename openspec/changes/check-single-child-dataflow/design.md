## Context

The existing parser, direct-call binding context, typed await opcode and
nominal TaskOutcome cases already identify the three special operations.
No new syntax is needed. The current scheduler can keep int32 and an
optional Channel<int32> capture, but this lane has no live local spill.

## Goals / Non-Goals

Derive the suspension boundary, preserve one launch and one exact delivery,
and admit scalar computation independent of names, output and business
values. Do not admit a second wait, Task arguments, inline unproven argument
computations, escaping bindings, closure captures, arbitrary effects, user
enum imitations or new ownership layouts. This does not replace the Unit
proofs or make typed execution the default.

## Decisions

1. Derive the first checked start ordinal, not a fixed PC. The ordered
   synchronous prefix consists of zero or more immutable int32/bool lets.
   A checked int32 local or literal supplies the sole argument of a private
   same-module int32-to-int32 async scalar leaf. Computations such as
   `n + 1` must be named first. This keeps the handoff operand unambiguous.
2. PC0 owns that prefix and the start. PC1 owns exactly the interval from
   the immediate await through the end, with Stop, zero masks, and no spills.
   Check the direct task read, delivered local, nominal subject and all
   three unguarded typed cases. Fresh post-suspension environments start
   with the captures, never the prefix, task or outcome. Only the Ready
   arm can introduce a payload. Branch-local names do not escape.
3. Check synchronous scalar bindings, expressions, direct private scalar
   return helpers, scopes and branches, with statement effects limited by
   the existing closed task-return policy. The scanner skips only the
   certified asynchronous edge (not its argument), scheduler delivery and
   nominal pattern declarations. Every arm and every reachable helper
   remains checked. A producer failure remains an independently recorded
   child failure even if the consumer maps Failed to a scalar.
4. Reject stale identities by comparing a source relowering with the
   cached body for the caller, producer and scalar helper, including the
   checked call, branch boundaries and scalar inputs. Identities are
   process-local and are not trusted as archive entries.
5. Both runtime paths must check the same ChildStart before execution.
   No alternate synchronous fallback is safe.

## Risks / Trade-offs

- A checked local is not automatically live across await. Reject at the
  offending use rather than synthesizing a spill.
- Rechecking cached statements and the closed graph adds admission cost.
  Future deduplication requires immutable, versioned checked storage.
- Ordinary Unit, multi-site, timer and scoped ownership proofs are not
  generalized here. Undo this experimental set together with its VM and
  native consumers; keep the existing flag off for ordinary builds.

## Migration Plan

Use one checked source on Windows: private source VM, cold ABI3 recheck and
fresh self-linked PE. Check prefix failure before a child is admitted and
producer failure after launch separately. Keep default rejection and
previous int32/Unit controls. No production readiness or platform claim
is made by a source-only proof.
