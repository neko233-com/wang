## Focused local receipts

Foshan, Windows x64: all six exact selectors below actually ran once in independent bounded Jobs and left no active processes. Frozen Core test receipt D3C536B55740041F7DC9FF43518191AF67412519E8C73B1F60B56E3D8951E3F2. The targeted strict change passed independently (A42AECA8F97DD3D106B3183988B8F6EA03D1BB8EA4B82A530D7FD875E6361129).

The ordinary VM fixtures explicitly hold one of two workers, park the checked observer, and require a third independent task to finish before releasing or cancelling the target. The private value tests drive the state directly without a scheduler producer. The scoped build froze a Core test binary and ran it with `--exact` for each selector in scope:

- `interp::ordinary_join::tests::ordinary_join_static_form_releases_worker_and_delivers_once`
- `interp::ordinary_join::tests::ordinary_await_method_parks_and_delivers_target_cancellation_once`
- `interp::ordinary_join::tests::ordinary_join_releases_worker_and_delivers_once`
- `builtins::task_value_tests::typed_value_waits_for_the_last_child_and_cannot_be_overwritten`
- `builtins::task_value_tests::typed_candidate_is_discarded_on_parent_cancel_or_child_failure`
- `builtins::task_value_tests::a_status_only_completion_cannot_acquire_a_value_retroactively`

No OS, native AOT, public typed result, or production-platform acceptance is asserted.
