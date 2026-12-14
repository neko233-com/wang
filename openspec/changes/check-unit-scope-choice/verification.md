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

## Integrated Foshan C2 receipt

- Exact tested source d274130a05a58452bf6643b4e14f3b8e90e972ac, Win64 COFF SHA-256 2C6A1AD47E9FB62064A2634E55DCD9047CBFD9FB2EE0C6D690CC3DF776711EA1. Experimental CLI B5E9B2B1E5A75A7F29078B17CA040521D22CFF823C8C7E5D69A5793A4CB06713 and same-source flag-off CLI D6F8D11E2431EBD65E9223802761DDA1C760EAF50A06A92F6C7F39CA4CE1277D.
- Windows focused enabled checks: 18 source, 9 cold admission, 2 scoped VM and 2 Win64 lowering. A separate MSVC run checked C1/C2 ownership and release accounting, TLS and prepublication failure, cancellation, authentic observer delivery under capacity refusal, and previous controls. The lexical Arc proof accepts exactly the shared fresh literal definition in the known typed role without replacing the handle; the unchanged frozen source and width, cast, alias and proof mutation contrasts were checked.
- Three original exercise_scope modes passed source VM, a separately created archive with loose source moved away and genuine self-linked Win64 PE: parent drains the observer, parent cancellation wakes it, and a real token wakes it. The target remains independent and the Arc count returns to baseline. The earlier C1 100-race program also passed source VM, cold and PE under the shared descriptor.
- Same-source flag-off focused 18 + 9 passed, and the original scope / scope_race fixture pair passed in VM and PE. No new residual Wang process; older C1 ABI3 refused the new file during source reproof before installation and ABI2 refused it before parsing. No public ABI, activation, main, or other platform changed.
- C2 here covers only exercise_scope, not resumed children, multi-observer failure or ancestor-cycle behavior in the full original scope. Do not register another fully migrated legacy fixture or claim production signoff.
