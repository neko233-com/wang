# F04 transitive package lock gate

**Source-only candidate.** No result is claimed here. Source baseline: 5f5121385d26eddd5908eb84726c5495ac0daefa.
Before execution, pin the integrated source and require a clean, scoped diff. Use Windows x64 with native Git first on PATH, an offline locked Cargo invocation and a bounded Job that owns all descendants before entry. Inspect each named result and require zero active processes after cleanup.

~~~pwsh
openspec validate honor-transitive-package-pins --strict --no-interactive
openspec validate package-registry-git --type spec --strict --no-interactive
cargo test --locked --offline -j 2 -p wang-cli --test git_update_ref --test local_path_lock -- --nocapture --test-threads=1
~~~

- [git_update_ref](../../../crates/wang-cli/tests/git_update_ref.rs): preserve the existing direct-reference test. The new transitive case creates a private origin (file transport only for updates), application, local maintainers and shared disposable cache. Ordinary commands prohibit Git transports. Confirm 11+11 at A after unrelated cache drift, checked source HEAD, stale unrelated rows, refusal of incomplete selected records, and byte equality of unaffected locks. Reject a tip inconsistent with an independent owner. Only after the owner opts into B may the application explicitly advance and print 22+22's result.
- With no root lock, independently incompatible parents must not retarget the same checkout during traversal or create a root lock. After alignment, require one shared record, or two for distinct aliases, without traversing the shared package twice. Reject an incompatible Git leaf lock at C before publication, then use the original B offline. Capture the three distinct private commit IDs printed by the new test.
- [local_path_lock](../../../crates/wang-cli/tests/local_path_lock.rs): a purely local graph and path override still require child-lock validation, without making a Git cache or touching a root lock.

The invariant is validation before the existing root write. No rollback of cached objects or checkouts, cross-process exclusion, durable replacement, remote-origin attestation, dirty-tree attestation, live watch-loop run or broad build/platform claim. Stable-identity queries remain separate. This gate concerns independently maintained DAGs, not path overrides intentionally pointed into the tool's own cache.
