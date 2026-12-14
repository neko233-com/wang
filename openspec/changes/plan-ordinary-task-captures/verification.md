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
scalar evaluations, checks the received payload and requires both worker trace
lines. It checks the saved caller's Arc value and owner count after each Join.
The separate existing channel-gated witness checks the live relative borrowed
versus owned capture counts against a same-backend synchronous parameter control.

An initially ungated worker count was not a valid oracle: the VM may begin the
worker before the launch builtin and the launch caller drop their evaluated Arc
argument copies. A stable candidate run missed the first worker trace when using
that oracle. The source VM launcher and ownership semantics are unchanged. The
supported checked shape deliberately has no Channel argument, so the live
count proof remains in the separate channel-gated compatibility witness.

Building both files under `crates/wang-cli/tests/support` with the baseline
compiler and with this change produced matching SHA-256 bytes for the entire
generated COFF (including relocations) and entire linked PE:

| Source stem | COFF SHA-256 | PE SHA-256 |
| --- | --- | --- |
| `ordinary_task_capture_plan` | `e3ba2931981a0c92b9f72a37a9e75f8d05187a7c8f14ac41c2308efb536a475c` | `5768de56ee56a24d0706105eafa4fa80ab0e5437b251aceeae687eef4eab0eb0` |
| `ordinary_task_invocation` | `08713f55c59a616b5279471d50145b8d3c552cc8cb33beb32768e1e802d1129e` | `10be49637cb28260972c91fedb40d722117587f0ef5f1b2a7e2268e724c24e76` |

The normalized runtime COFF remains
`94134eceb0a1e14886922d60153b015cc0210b167c7ab7042a2090f1df60a6f5`.
Neither the replacement nor the equivalence evidence establishes an initialized
runtime cleanup ledger, ownership handoff on denial, unwind, disposal, record
release, or a change to the public Task contract. Hosted/cross-platform execution
was not run. The remaining proof is tracked in
[the invocation handoff design](../design-owned-task-invocation-handoff/design.md).
