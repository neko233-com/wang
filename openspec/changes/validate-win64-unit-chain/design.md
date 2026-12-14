## Context

B1 already carries Unit results in callback controls 3/4/5 and uses control 2 only to release. All twelve spill slots remain available. The topology, not identifier spelling or distinct handle values, determines what each wait observes.

## Goals / Non-Goals

Support only the coordinated three-site shapes and private synchronous driver entry. Keep existing scheduling, cancellation, owner cleanup, legacy Join and signed child behavior. No new thread, per-PC handle or public caller path.

## Decisions

- Bind one checked proof to each PC, including its await, operand, parameter name, selector, edge, incoming mask and prior outgoing mask. Shared proof verifies the actual source statements and owner initialization.
- Three tasks and a non-null channel select 0→1→2, targets `0x70024`. Two tasks, an Arc and a Boolean select 0→1→0, targets `0x30004`. Both require three sites and edges `0x402`. A two-site pair with the same latter word still requires edges `2`. Reuse bit 40 and exactly four certified raw arguments. Require the slot-2 owner bit only for the revisit; its Boolean must encode 0 or 1.
- All Task captures are process-lifetime registered handles. Validate every marked slot under the existing registry lock before transfer. Equal values do not merge observations. One dormant ticket links only to the current dependency, and cancellation unlinks it before releasing. Do not retain Task as Arc. The generated cleanup continues to release retained captures and only initialized spill owners once.
- Make a marked driver local, authenticate expression ID and target before evaluating direct arguments, exclude it from named callback and read-window lookup, and reject a detached task thunk. Do not rely on absence from application exports to enforce the call contract.

## Risks / Trade-offs

The compiler, shared proof, and embedded COFF are a single local integration unit. Revert together. The C probe cannot establish generated Arc release or actual linker behavior.

## Ownership

Native lane: `crates/wang-aot/src/{lib.rs,typed_unit.rs,runtime.c}`, `crates/wang-aot/tests/fixtures/windows_unit_chain.c`, this change. Checker owns driver registration and the two Wang fixtures. Integration owns object generation and the guarded compiler, VM and PE gates.
