## Source and proof

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-select-diamond/verify-source.ps1`. This only compares source. Use the isolated compiler for `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_select_diamond`.

Both graphs have four PCs with edges 0x80806. The retained route selects 0,1,2,0 (0x70024), condition ordinal 4 and root mask 7. The four-Task route selects 0,1,2,3 (0xf00e4), condition ordinal 2 and root mask 1. PC1 alone initializes slots. No arm writes back. Keep earlier chain controls distinct despite selector overlap.

## Execution gates

Run the two fixtures in source VM, source-absent cold and self-linked Win64 PE with matching runtime, owned process deadlines and guaranteed cleanup. Compare the retained case to the existing branch stdout and stderr contract: four choices, two successful convergences, arm fault then condition fault, original ownership assertions.

Never start the gated case without its controller. Use a fresh directory per choice, create `branch-take-false` only for the false case. Observe `branch baseline`, `choice committed`, then the selected arm completion. At each epoch inspect OS threads and signal the matching `branch-release-first`, `branch-release-selected`, `branch-release-final` file. Require one final convergence, no extra output or stderr, and no new dormant worker. Confirm the unselected Task stays pending until its explicit release.
