## Context
AOT backend emits std::vector<WValue> from expression lists and copies arguments into Wang locals. Dynamic calls and native glue also exist.
## Goals / Non-Goals
Remove transient argument ownership without reordering argument expressions, changing mutable sharing, capturing temporary storage, changing public C ABI or requiring C++20. No changes to VM, core AST or Cranelift.
## Decisions
Non-owning read-only range in C++17, directly constructed by the caller from a braced expression list or an existing dynamic vector. All borrowed storage valid through the call expression only. Parameters remain copied WValues. Worker and server callbacks construct ranges inside callbacks, never capture them. Preserve validation and error messages.
## Risks / Trade-offs
Full-expression lifetime is essential. Test nested calls, mutation, aliases, strings, task and interface users, and bytewise compare representative native game traces. Respect existing local edits; no sibling project changes inside this compiler change.

## Experiment decision

Keep only the non-owning argument view. A second trial specialized typed list method dispatch; over 1,800 frames and nine alternating pairs on MSVC its allocation count was identical, but median mean times were 3.36% and 5.08% slower, respectively. Removed the second trial. Local BlackEngine evidence build/game-budget/c359ab57f26a42bc83d455892287d60e. A single test run is not evidence that every specialization is slower.
