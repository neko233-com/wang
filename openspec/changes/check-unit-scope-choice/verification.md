## Source gate

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-scope-choice/verify-source.ps1`. Compare against the original scope control, preserving all three mode bodies, gates, cancellation and assertions. The rest of the control is not evidence for this candidate.

## Directed checks

Use `cargo test -j 2 -p wang-core --lib --test checked_unit_await unit_scope` in the isolated toolchain. Check direct and bound delivery, incompatible cached bodies, swapped callback references, token states, wrong arity, stale IDs, extra assignments, aliases and untrusted driver entries. For cold checks shift IDs and permute roles consistently.

Run `crates/wang-core/tests/support/typed_unit_exercise_scope.wang.txt` as the new CLI case. The exact stdout lines are:

```text
parent drained child
parent woke dormant child
token woke dormant child
```

Require success, empty stderr, no duplicate effects and the original StrongCount check. Parent and token cancellation are not failures: the observer must be cancelled and the external target remains pending until its separate gate opens. Keep C1 as an inline control. Bound every process and wait for owned cleanup even on failure.
