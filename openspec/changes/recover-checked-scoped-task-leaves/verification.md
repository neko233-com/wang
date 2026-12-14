# Windows checked scoped Task leaves

Baseline: official `b365033eb43a5727ca3cc0ac626a87142ec98741` on NEKO233.
The existing checked leaf grammar and failure-return proof are unchanged. One
checked site now records linked or unlinked membership alongside the resolved
worker. The checked scoped call selects the existing VM linked fallible mode and
the existing native linked fallible entry; runtime C, observers and the
normalized Win64 runtime COFF are unchanged.

```powershell
cargo test -p wang-cli --test resumable_task_parity windows_checked_ --offline
wang format crates/wang-cli/tests/support/checked_scoped_task_leaf.wang --check
openspec validate recover-checked-scoped-task-leaves --type change --strict --no-interactive
```

## Same source VM and fresh default PE

The standalone fixture was run via source `wang run` and a fresh default
self-linked `wang build --no-plugins` without a compiler override. Both exited
zero. Exact stdout:

```text
sibling survived failure
parent recorded failure
sibling inherited cancellation
parent recorded failure
scoped checked leaf returned
ordinary site stayed unlinked
```

Exact stderr is three lines, each `wang: task panic: scoped checked leaf failed`.
None of the failed workers executed its later statement. In the first case the
observer joins the checked leaf, sees it Failed and the
parent pending behind a channel-gated sibling, then releases the sibling. The
sibling completes and the parent fails. In the second case the same gate is
never released. The observer first joins the failed leaf, then explicitly
cancels the parent. The sibling joins Cancelled without producing its payload;
the scope reports Failed rather than Cancelled. This proves the established
precedence in a controlled order, not a race with the checked leaf's panic.
The passing checked scoped leaf returns normally. The same compiled failing
leaf is then started through ordinary unlinked `Task.Launch` in another
scoped parent; that parent completes, proving the linkage is site-specific.

## Exclusions

A named scoped worker that calls a helper remains unproved even if another
explicit `Task.LaunchFallible` site proved its linked failure closure. The
source VM still logs the legacy error and continues; the PE exits 1 before the
observer, with its original ordinary diagnostic. A function-valued alias is
still rejected by `Task.LaunchScoped` checking. The explicit hosted-compiler
override is rejected for a reached certified scoped site, before invoking that
compiler. The three existing checked ordinary controls also pass unchanged.

No independently timed cancellation of a running checked leaf was attempted.
Other targets, hosted execution, runtime admission, ownership reclamation and
ordinary Task behavior outside the checked proof were not enlarged. The
historical gap and wider convergence plan remain in
[the original audit](../plan-checked-task-terminal-failure/verification.md).
