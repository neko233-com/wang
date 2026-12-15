## Pending local receipts

Only source changes and fixture definitions are recorded here. Actual targeted tests and strict OpenSpec validation remain pending; none of the following is a run result.

The ordinary VM fixtures explicitly hold one of two workers, park the checked observer, and require a third independent task to finish before releasing or cancelling the target. The private value tests drive the state directly without a scheduler producer. After an approved targeted build, use the existing Core test binary with `--exact` for each selector in scope:

- `interp::ordinary_join::tests::ordinary_join_static_form_releases_worker_and_delivers_once`
- `interp::ordinary_join::tests::ordinary_await_method_parks_and_delivers_target_cancellation_once`
- `interp::ordinary_join::tests::ordinary_join_root_close_unlinks_without_cancelling_peer`
- `builtins::task_value_tests::typed_value_waits_for_the_last_child_and_cannot_be_overwritten`
- `builtins::task_value_tests::typed_candidate_is_discarded_on_parent_cancel_or_child_failure`
- `builtins::task_value_tests::a_status_only_completion_cannot_acquire_a_value_retroactively`

No OS, native AOT, public typed result, or production-platform acceptance is asserted.
