## Context
The writer emits every active field; the reader does not run constructors or defaults for missing fields. A release-history check alone therefore cannot certify an older writer's output for direct import.

## Decisions
- Share the existing declaration evolution check unchanged. Only after it passes, walk the reader's numeric IDs in order and report the first ID absent from the writer. Retained type equality and retirement pins are already checked.
- Compare only the two checked programs. Borrow both engines immutably until obtaining an owned verdict, including the same-engine case. Only a declaration error needs exclusive reader access for the existing diagnostic channel.
- The C entry uses explicitly sized UTF-8 names. Hosts must supply live, idle engines from this library and must not re-enter during a callback. ABI v1 cannot prove availability of a newly exported function.

## Non-goals
No execution, load, import, migration, new default values, trust decision, save inspection, all-history guarantee or change to release policy. The check can reject a declaration pair whose one sample happens to decode: history is part of this gate. Actual bytes always require normal import.
