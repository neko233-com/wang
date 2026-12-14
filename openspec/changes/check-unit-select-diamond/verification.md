## Source and proof

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-select-diamond/verify-source.ps1`. This only compares source. Use the isolated compiler for `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_select_diamond`.

Both graphs have four PCs with edges 0x80806. The retained route selects 0,1,2,0 (0x70024), condition ordinal 4 and root mask 7. The four-Task route selects 0,1,2,3 (0xf00e4), condition ordinal 2 and root mask 1. PC1 alone initializes slots. No arm writes back. Keep earlier chain controls distinct despite selector overlap.

## Execution gates

Run the two fixtures in source VM, source-absent cold and self-linked Win64 PE with matching runtime, owned process deadlines and guaranteed cleanup. Compare the retained case to the existing branch stdout and stderr contract: four choices, two successful convergences, arm fault then condition fault, original ownership assertions.

Never start the gated case without its controller. Use a fresh directory per choice, create `branch-take-false` only for the false case. Observe `branch baseline`, `choice committed`, then the selected arm completion. At each epoch inspect OS threads and signal the matching `branch-release-first`, `branch-release-selected`, `branch-release-final` file. Require one final convergence, no extra output or stderr, and no new dormant worker. Confirm the unselected Task stays pending until its explicit release.

## Combined Foshan Windows x64 receipt

Tested code b413116e849a312f2a35ba611475da2808d0ec68, rebuilt FS COFF 41A5CE2146DA6E8AE2D80079F3EF35ECE1EDEF4929A8AAD9D714EF522947F79F. Enabled CLI F17E4041B19DEE674F361ED62829E208CD00F0F0739D1F380C1663789D5709E8; disabled CLI F6FB9AF84B7C7CDC700B37D9A3D422AD8E8B7ACE3AB400A6CA1B434B0559A6F0.

Directed Rust: checker 3, ordered graph proofs 2, native lowering 1. Both transformed original fixtures passed actual source, source-absent cold package and self-linked PE. Source/PE preserve selector-evaluated-once, queried ownership, successes and exact two ordered failures. Both gated choices reached native thread inventory 5 -> 4 -> 3 without introducing a new thread. The separate bounded C probe checked one chosen waiter, no losing waiter, retirement and cancellation. Same-source disabled CLI ran both untouched legacy fixtures in VM and PE. Previous enabled ABI3 reader refused the new plan on reproof before installation, exact disabled ABI2 and W17 ABI2 rejected the archive header. No remaining private child processes. Archive SHA-256: branch 7AAD33503FB4E9B40DEE91990AADC99064E49A30C5C8EC1324926623062989A4, branch_workers 4D7F2975949FC0975EF84B35E3101497750B993BA4195682995EB40978A5CC06.

This is local opt-in coverage only. No default activation, scope race, combined all-typed scope or whole-repo completion.
