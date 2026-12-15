## Reuse the terminal proof

The checker and register lowerer already produce `Return(Reg)` after evaluating the selected expression. The verifier requires the exact function result kind, definite initialization on all incoming paths, and no outgoing edge. The existing scalar Win64 emitter uses the same register as its one typed native return value. The range planner may therefore accept any such internal terminal edges within the existing bounded graph. This does not add an instruction, continuation, block transfer or owner cleanup.

The Win64 slice still requires one nonnested signed int64 exclusive range with a captured limit and a matching actual latch. Calls, while, division and remainder, non-scalar ownership and conversions, native-test mode, worker-specific and resuming frames remain outside it. A graph with no real latch does not enter this tier, even when its remaining body would simply return. Keep the previous rejected paths and emit no partial graph instructions.

## Control and recovery

Poll only on the accepted range edge before the first body instruction, not at range exhaustion or on any return. The existing typed cancellation result is distinct from either successful early return and the result after the loop. Normal continue/break, retained cursor and copied scalar values keep the existing transfer behavior. No cancellation or recovery policy is shared with while or with test/task failure handlers.

## Gate

Use the real native function-body lowering route. Follow actual CLIF operand definitions to the two selected parameters and induction word, and prove each branch returns the correct value without a successor, while cancellation and exhaustion are distinct. The new VM test checks actual register dispatch; the adjusted fallback control tests no-latch, ownership, calls, while, nesting, division/remainder and the native case mode without executing these controls.
