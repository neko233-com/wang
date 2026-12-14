## Inputs and boundaries

- Production control: `crates/wang-cli/tests/support/resumable_task_race.wang`.
- Isolated source data: `crates/wang-core/tests/support/typed_unit_race.wang.txt`. Treat its contents as Wang source, not another installed example.
- Focused checker groups: `cargo test -j 2 -p wang-core --test checked_unit_await --test checked_async_child`. Use separately compiled enabled and unset configurations; do not set a runtime flag to try to switch semantics.

Reversing the two substitutions (launch, await plus terminal match) reproduced the control source exactly after line-ending normalization. The control is unmodified. This source check and local formatting checks do not establish that any runtime race passed. Record backend evidence only after bounded coordinated runs on the integrated tree.

## Foshan combined Phase-A receipts, local only

- Source candidate `17ea708b63625576874bf8380e0fd6b8ef5c8d8e`; regenerated MSVC runtime COFF SHA-256 `970fc23a3b388a3d90157501b26249989172ced515b8c19db656751e208262fd`. Enabled CLI SHA-256 `e84ed03a1502b25db17e86f25648f8c2373aaba362d1f3b0610ecf4ddd9809b3`.
- Enabled targeted groups: checked Unit/retained int32/archive groups passed 4, 3, and 4; scheduler/terminal group passed 5 including the guarded VM Unit scope/cancellation test. Same migrated fixture completed 100 ready-versus-cancel iterations in source VM, cold archive with loose source removed, and a fresh self-linked Win64 PE. All used its original completion/single-delivery predicates and each-iteration Arc baseline assertion.
- Two pinned historical readers rejected the actual generated archive before installation: ABI 2 at the compatibility gate, and the prior private signed-int32 ABI 3 through semantic recheck. The rebuild of this same source with the experimental capability off passed scoped checker/archive tests, rejected ABI 3 before install and ran the unchanged legacy race in VM and fresh PE.
- Time-bounded groups had no newly residual Wang processes. The C probe and VM scheduler tests cover the distinct outcomes and drain, but a distinct user-level three-way nominal observer on actual Win64 PE remains open. These are selected Windows groups, not the complete Phase A, retained fixture census, full gate, or permission to enable on main.
