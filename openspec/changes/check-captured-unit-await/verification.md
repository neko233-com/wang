## Inputs and boundaries

- Production control: `crates/wang-cli/tests/support/resumable_task_race.wang`.
- Isolated source data: `crates/wang-core/tests/support/typed_unit_race.wang.txt`. Treat its contents as Wang source, not another installed example.
- Focused checker groups: `cargo test -j 2 -p wang-core --test checked_unit_await --test checked_async_child`. Use separately compiled enabled and unset configurations; do not set a runtime flag to try to switch semantics.

Reversing the two substitutions (launch, await plus terminal match) reproduced the control source exactly after line-ending normalization. The control is unmodified. This source check and local formatting checks do not establish that any runtime race passed. Record backend evidence only after bounded coordinated runs on the integrated tree.
