## Context

Both scalar register lowering and scoped scalar read-window admission consume `MatchPlan::exact_scalar`. A terminal edge is required for a fully initialized result register. The generic checked match paths also share the structural plan, but must retain their original pattern and runtime diagnostics.

## Decision

Track only source Bool literals that precede the final arm and have no guard, after verifying checked subject, pattern, guard and result types. A final unguarded Bool literal can supply the terminal edge if its complement appeared unguarded earlier and the final value was not already covered. Other forms retain the existing final wildcard requirement. Only the exact-scalar view presents its certified tail as an unconditional edge; it never mutates the AST or an ordinary match plan. The scalar register graph can omit that final literal check while the earlier decisions, all guards, and all result bodies keep their checked source order.
