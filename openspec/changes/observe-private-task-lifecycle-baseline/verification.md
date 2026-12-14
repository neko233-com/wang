# Windows verification

Baseline: official `df5649893271042602d0772c7598a1ff28f54102`, NEKO233 Windows x64 with the MSVC Rust toolchain. Run the focused proof with `pwsh -NoProfile -File scripts/verify-windows-private-task-lifecycle.ps1`.

`crates/wang-core/tests/fixtures/ordinary_task_lifecycle.wang` uses only real checked Wang operations. One ordinary scoped task acknowledges a channel and cannot finish until the root releases a separate channel. The root asserts that it is not done at the held marker. After joining it, the root checks a real alias after 128 sequential ordinary launches and joins. There are no sleeps or elapsed-time assertions for correctness. Each exercised process is hard-bounded by the harness.

| Checkpoint | VM pending / nonterminal / terminal | Private PE pending / nonterminal / terminal |
| --- | --- | --- |
| Successful channel handshake, before release | 1 / 1 / 0 | 1 / 1 / 0 |
| After the actual VM/program-root drain | 0 / 0 / 129 | 0 / 0 / 129 |

Ordinary `wang run` and fresh default self-linked PE both exit 0 with stdout `task-lifecycle-held`, then `task-lifecycle-return`, and empty stderr. The private PE preserves the same stdout and exit, with the two explicit observations on stderr. The in-tree linker uses the exact generated object from the ordinary build; in the measured run its SHA-256 was `9fd2cae4dacb75e3477d37582d7dab7089118ad83959239c67ae391436cffecf`. The production freestanding runtime object is unchanged (`f01c497af6027899253ac664c805d5bc37711e78b4ad8582829806aea629a6a4`).

The private VM counts only its own scheduler's registered records. The private native translation unit wraps the normal print/entry boundary without changing the shared runtime, linking decisions, dispatch or drain. It **does not** call an extra drain and is not a production PE or public measurement API. `pending` is an existing scheduler obligation count, `running` counts *non-terminal registry entries* rather than CPU workers, and `terminal` is historical registry count, **not** reachable alias count. Neither backend gains reclamation, a public Task/IO API, observer ownership, a new quota, cross-platform evidence or a memory/latency claim.