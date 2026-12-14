## Boundary

Scope agreed at `772d513`; the checker and fixtures use the sealed isolated A baseline `65c51f7`. **Not a release or runtime acceptance receipt.** B1 covers three controls, six workers, ten direct starts and twelve static waits. Keep the ordinary direct-start rule, lexical root drain in plain main, and the same checked terminal spelling at each PC. Never let a checked Unit wait run synchronously.

## Checker and IR

1. Keep legacy Join and Unit admission separate. A legacy launcher must not authorize a Unit projection. Admit only the existing checked pure captures, ordered as `[Task, Task, Channel<int>]`, `[Task, Task, Channel<int>, Arc<int>]` or `[Task, Task, Arc<int>, int]`. Slot 3 in the last form may be zero. No other Task, alternate selector, deadline, produced child, branch containing a wait, loop or third site.
2. Check a root straight line with two inferred immutable await bindings, each immediately followed by an exhaustive nominal match. Bind the target local, exact await, operand, match and subject IDs separately at each PC. The two Task **values** may be equal; the sites, operands and tickets are not interchangeable. No alias or shadow, guard, wildcard, escaped outcome, double consumption or unchecked helper.
3. Retain `plan.unit_await` as the first descriptor and whole-graph marker. Add `plan.unit_site(pc: ResumePc) -> Option<&UnitAwait>` over that head and a private tail; never duplicate the first proof. `unit.matches(project, worker, plan)` on the head must authenticate **all** sites before registration. Require ROOT PC1 → PC2 → Stop, slots 0 → 1, ordinary `packed_targets() == 0x30004`, `packed_edges() == 2`, zero loop/writeback metadata and the exact incoming/new/owned masks. An absent or mismatched PC is a protocol error, not a Join.
4. Reuse the captured-site builder, ranges and checked spill pass. Retain both instructions of each await/match pair in its PC. Reserve its binding name, but exclude **only** the proven transient nominal outcome from spilling. The projected bool and ordinary locals follow the existing conservative spill rule; do not eliminate a slot based on apparent last use. The cleanup scanner must visit every subject, result, branch, helper and failure path. Only the three authenticated pattern spellings at their own site are non-executable.
5. The VM and Win64 lowering must select `plan.unit_site(pc)` and check the matching slot/name and operand before consuming the ready ticket. Register the next dependency only after a successful step and spill commit, using the same scoped task. Do not re-evaluate the start or earlier statements. Cancellation of the waiter stops its continuation; target cancellation is one observable outcome.

## B1 live state

Masks below describe what the existing conservative pass must publish on a **successful** PC1, not semantic liveness optimization. All PC1 incoming masks are zero. PC2 imports exactly this mask and adds no spill. Owners in captures and owners cloned into spills have separate cleanup obligations.

| Control · worker | Starts | Saved locals in order | Mask | Required behavior |
|---|---:|---|---:|---|
| two_joins · work | 5 | first_ok, retained Arc, saved int | 7 | Both readiness orders; target cancelled at either wait; same Task in both slots; waiter cancellation at PC2 removes the ticket and prevents a late send. |
| two_joins · partial | 1 | a, held Arc, saved int | 7 | Division fails before transfer. Clean the local clone; no published partial mask or second registration. |
| two_joins · final_trap | 1 | a, held Arc, saved int | 7 | Division at PC2 skips the later argument and consumer. Clean imported and captured owners once. |
| two_joins · drain_two | 1 | started | 1 | Dropping the handle does not detach. Preserve main-return before second-drained and drain the parent scope. |
| two_race · waiter | 1 | a, held Arc | 3 | 100 races after the first send. At most one second send, exactly one on completion; all retained counts return to baseline. |
| two_workers · middle | 1 | a, retained Arc | 3 | No occupied waiter thread at either gate; cancellation prevents the second body and releases the clone and capture. |

## Private Win64 handoff

Do not store a Unit terminal in the last spill: group B's eight-site control needs all twelve. In the matched runtime and generated thunk together, carry Unit Ready / Cancelled / Failed as **private controls** 3 / 4 / 5 through the existing callback argument. Validate the wide control before narrowing; project by nominal descriptor, not by treating an integer as a Wang result. Keep legacy 0/1 independent, produced int32 control 0, and 2 strictly release-only. No body on release. Reject an invalid PC, route, mask, ticket, cycle or unknown control before executing code. The marker is not a new public ABI.

For B1 validate the two selectors and task mask, both non-null registered targets and the non-null third capture. Require an absent fourth slot to be zero; distinguish Channel + non-null Arc from Arc + scalar (including 0) with the existing private width and slot-2 owner certificate. Consume only the registration certificate bits 41–43. Keep the Unit marker (bit 40) **and all validated selectors** when parking again. Allow the same Task in two fixed slots. Never change alternate-loop distinctness. Rebuild and link the matching COFF object, and authenticate its identity for the candidate rather than reusing a separately built binary.

## Deferred groups

- **B2, chain + chain_workers:** four starts, nine waits. `drive → chain` needs a checked non-main entry. `chain` saves [a,x] then [b,y] (masks 3 → 15), tests cancellation at each PC and signs 1, -2, 3. `spill_failure` observes slots 0 → 1 → 0, saves [a,held1] then [b,held2,saved] (3 → 31), and traps before or after the second commit. `parked` needs three Task captures, saves [a] then [b] (1 → 3) and requires three independently measured dormant windows.
- **B3, sequence_limit:** one discarded main start, one Task, eight observations. The seven bool projections before the final PC plus five integers consume **twelve** spills: masks 7, 31, 127, 511, 1023, 2047, 4095. No payload alias, reserved spill or deferral of the final sum. Expected final value 39. Reject a ninth site and a thirteenth spill.

## Rollback

Keep the original controls and the previous complete isolated toolchain. Stop new launches and drain before restoring the matching compiler, runtime object, archives and source. Never transplant a live continuation, relabel a package or mix old and new control conventions.
