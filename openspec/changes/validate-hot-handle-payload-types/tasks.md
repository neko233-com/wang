## 1. Precommit migration guard

- [x] 1.1 Trace `Vm::load`, global/field migration, the explicit schema pass and the strong/weak tag-only cases.
- [x] 1.2 Require equality before handle cloning in `crates/wang-core/src/interp.rs`; document the narrow contract in `docs/hot-reload.md`.
- [x] 1.3 Add rejection-only and healthy-reload controls in `crates/wang-core/tests/hot_handle_reload.rs`.
- [x] 1.4 Check formatting of the new test and validate this OpenSpec delta.

## 2. Combined verification

- [ ] 2.1 Run `cargo test --locked --offline -j 2 -p wang-core --test hot_handle_reload` in the coordinated Windows build. The mismatch cases call only the loader; they must not run the incompatible generation.
- [ ] 2.2 Check the existing live-Arc control with `cargo test --locked --offline -j 2 -p wang-core --test f4_hot_publication repeated_hot_init_rejections_never_submit_workers_or_touch_shared_old_state`.
