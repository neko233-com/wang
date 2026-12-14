# Verified on Windows x64 MSVC

Baseline: official `1133ebae50ce85e7c3c297d0a1bb2dcd845dfe3b` on NEKO233.
Focused checks:

```powershell
cargo test -p wang-aot --lib ordinary_plan_classifies_exact_operands_without_claiming_legacy_channel_or_clone --offline
cargo test -p wang-cli --test resumable_task_parity checked_ordinary_task_ --offline
wang format crates/wang-cli/tests/support/ordinary_task_capture_plan.wang --check
openspec validate plan-ordinary-task-captures --type change --strict --no-interactive
```

The compiler accepts zero and four supported capture slots, preserves the exact
checked operand order, and distinguishes a local Arc borrow from an owned Arc
constructor or direct Wang return. The existing Channel and Arc.Clone cases are
not proven by this plan. Only ordinary `Task.Launch` on the Win64 MSVC target
consults it; other launch forms/targets keep their existing lowering.

The same Windows Wang fixtures passed in the source VM and fresh self-linked PE
(`--no-plugins`, no external compiler override), with exact stdout, empty
stderr and exit zero. The checked fixture brackets each Arc between observable
scalar evaluations and joins before observing the retained caller handle. Arc
claim counts are relative to a same-backend synchronous-parameter control, not
an assertion of equal raw counts across backends. The separate existing witness
uses a channel gate and confirms unchanged fallback.

Building both files under `crates/wang-cli/tests/support` with the baseline
compiler and with this change produced matching SHA-256 bytes for the entire
generated COFF (including relocations) and entire linked PE:

| Source stem | COFF SHA-256 | PE SHA-256 |
| --- | --- | --- |
| `ordinary_task_capture_plan` | `1c7034e80bf65e1912749b0368777e11c38ea8a9924e40af6ddd67d8399adca0` | `9af23d70eb1b1167299ffec38d801cfed0f8ffb86896a04a2d3a01d16b951106` |
| `ordinary_task_invocation` | `08713f55c59a616b5279471d50145b8d3c552cc8cb33beb32768e1e802d1129e` | `10be49637cb28260972c91fedb40d722117587f0ef5f1b2a7e2268e724c24e76` |

The normalized runtime COFF remains
`94134eceb0a1e14886922d60153b015cc0210b167c7ab7042a2090f1df60a6f5`.
Neither the replacement nor the equivalence evidence establishes an initialized
runtime cleanup ledger, ownership handoff on denial, unwind, disposal, record
release, or a change to the public Task contract. Hosted/cross-platform execution
was not run. The remaining proof is tracked in
[the invocation handoff design](../design-owned-task-invocation-handoff/design.md).
