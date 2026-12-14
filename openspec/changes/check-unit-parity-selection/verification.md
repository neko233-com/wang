## Focused checks

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-parity-selection/verify-source.ps1`. With the isolated compiler enabled, run `cargo test --offline --locked -j2 -p wang-core --lib --test checked_unit_await -- unit_range_`. The six selector cases use `unit_range_parity_`. Recheck the disabled build separately. These groups must not launch the gated worker.

The three sites have 5, 6 and 4 instructions, one unguarded signed Range at ordinal 5 and one compound Store at ordinal 3 of PC2. The trip count is 4. Incoming masks: 0/7/6; new: 7/0/0; writeback: 0/4/0; exit: 7/6/6. Retain mask 7 on the backedge. Edges are 0x602 and compact targets are 0x224f0034. Budgets 3/2/1/0 select capture slots 1/2/1/2. An all-zero alternate bitmap is invalid even though it packs to the same word.

## Gated execution oracle

Never launch this fixture unattended. For each backend, use a fresh directory, a deadline per marker and one owned process. Start with no release files. After `alternating baseline`, create `alternating-release-first`. After `even target pending`, create `alternating-release-even`. The main function cancels the even target and checks its Join. Require -10 followed by `odd target pending` before creating `alternating-release-odd`. Require 11, -12, 13 and `alternating exit pending` in order before creating `alternating-release-final`. The saved sums are -10, 1, -11, 2. Expect `alternating converged`, exit zero and no stderr. For the native process check one fewer original thread at each of the three park points, with no replacement worker. On error, release gates and reap only the owned process in a finally path.
