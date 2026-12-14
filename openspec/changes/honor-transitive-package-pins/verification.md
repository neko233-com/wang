# F04 transitive package lock gate

Foshan Windows x64 MSVC. Production source `2f0542bbbf5974ecab7fd4d8132ba7e70bd65704` atop `5f5121385d26eddd5908eb84726c5495ac0daefa`; accepted source `88f6e0c207bb8fabe80f6ecc8cc09b5924a67376`, tree `2d8549e7e67f2bc1fcb49b4891ac8d9471bfce1e`. The second commit changed one test file only. Three Windows integration cases passed; both targeted OpenSpec 2.4.1 checks passed.

## Reproduction

Use native Git first on PATH, an isolated target, no optional Wang switches, dev and test debug info set to zero, and a bounded Job assigned before entry. The direct and transitive Git fixtures own their files, origin, Git configuration and Wang cache. Updates allow file transport only. Ordinary commands disable Git transport. No user repositories or external hosts participate.

~~~pwsh
cargo test --locked --offline -j 2 -p wang-cli --test git_update_ref --test local_path_lock -- --nocapture --test-threads=1
openspec validate honor-transitive-package-pins --strict --no-interactive
openspec validate package-registry-git --type spec --strict --no-interactive
~~~

## Accepted local evidence

- [git_update_ref](../../../crates/wang-cli/tests/git_update_ref.rs), 2 passed in 34.89 s. The unchanged direct case distinguished remote branch, tag and default HEAD. The transitive case exercised a two-parent graph and a second project sharing the same disposable Git cache.
- A (`400223fbd065457325840ab219c6bd6d61f6faa3`) returned 11 per branch. After the peer moved the installed cache to B (`fb44526b3eecb8a68149f4b7093f26d5e30fba02`), ordinary run printed `22\n`; ordinary check and get also restored the actual checkout to A. A missing independent lock or unrelated stale row did not displace the application pin. Selected missing and short commits were rejected.
- Explicit update could not move the application to the fetched B while an independent lock still pinned A. After both maintainers independently selected B, ordinary get, check and run all refused the conflicting application A with exit 1, the expected diagnostic, no success output and all three locks byte-identical. No edge could select A, so HEAD had to remain B. Explicit application update succeeded only with matching fetched and independent commits; run printed `44\n`.
- Without an application lock, the first parent's B was selected over installed A. The second parent's incompatible A could not switch it back: get, update and run rejected without creating an application lock or modifying either independent lock. After alignment, the shared checkout produced one record for the common key or two for distinct aliases, and only three resolved packages. C (`56616a15d229603ed34b39bb27b0cb7912fb98c5`) had an incompatible Git leaf lock. Refresh rejected version 2 without changing the application lock; ordinary offline run restored B.
- [local_path_lock](../../../crates/wang-cli/tests/local_path_lock.rs), 1 passed in 0.77 s. The pure path graph and path override preserved child-lock validation and left the application lock and cache alone.

## First attempt and cleanup

The first run passed the direct case but failed a new test assertion on cache HEAD at line 324; Cargo stopped before the path test. The assertion assumed a failure on one edge would keep every checkout unchanged. In that setup the other parent had **no** applicable pin and could legitimately use the application pin while the loader collected diagnostics. The first log did not identify the command within the loop. The corrected fixture logs command labels, independently updates both parent locks, and still asserts exact HEAD, diagnostic, exit, no success output and unchanged locks. The separate mixed-parent diamond still requires an already selected checkout to remain unchanged. No production change or separate CLI rebuild was needed.

| Supervised command | Exit and cleanup |
|---|---|
| First Cargo, 780 s bound | PID 49064, exit 101 in 148132 ms. |
| Fixture-corrected Cargo, 780 s bound | PID 63472, exit 0 in 37392 ms. Three passed, zero filtered or ignored. |
| Change and canonical spec, 30 s each | PIDs 108272 and 16160, exit 0 in 513 and 498 ms, respectively. Both Jobs drained naturally. |

Each Cargo root exited, but one unclassified member remained in its own Job after the 8 s grace period. Only that Job was stopped. All four Jobs were confirmed empty and their roots exited. No natural-drain claim for Cargo.

## Artifact identities (SHA-256)

Both test dep-info files name the isolated `debug/wang.exe`; its SHA equals the linked CLI's. That CLI and its dep-info had identical digests and modification times across both runs. The test executable for `git_update_ref` changed, not the CLI. The core dep-info lists the loader, manifest and both graph and update modules.

| Artifact | SHA-256 |
|---|---|
| CLI | `AB7EA8EB469DFCCCB3B5B26E350261347DD17BCDE57DBAF4BEA9D742765CB0FE` |
| CLI dep-info | `28A98789331FFE7C550A64B6B4D0D45EE17690194434B48F583AB6A66D58A822` |
| Accepted Git fixture executable | `66E8634985C0559DF5217E76256B7592E2F2C56EE4D37DB9639F48EBE97583D1` |
| Local path executable | `79B2B375286FE4DAEE0799EE853E6DBFB8AE5F6308489ECCB5EE901E10B90D75` |
| First Cargo stdout | `457158C88794D335F75B6AAA6A9160C76D5071A1E2FB86409AD7A3276FA55F9A` |
| Accepted Cargo stdout | `63C0EDAFE605CACE651305FE7747CAB1724257B28358837B64EA78FF561D13F9` |
| Accepted Cargo stderr | `125C022AE3007ACA41698FE74AD99320F5DEFA4558771ACDF2346C6184276A04` |

This is validation before the existing root write, not rollback of fetched objects or checkouts, concurrent writer isolation, crash-safe replacement or recovery from a failed OS write. It does not attest remote origins or dirty trees, exercise a live watch loop, target an override into the package cache itself, or certify the full module contract, other platforms or release readiness. Durable identity queries retain separate requirements.
