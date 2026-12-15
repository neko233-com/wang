## 1. Implementation

- [x] 1.1 Move the initial source program after retaining only watch inputs.
- [x] 1.2 Move the initial decoded program at both archive launch sites.
- [x] 1.3 Add the finite CLI startup helper test and explain ownership in `docs/hot-reload.md`.

## 2. Windows focused checks

- [ ] 2.1 Run `cargo test --locked --offline -j 2 -p wang-cli --bin wang run_start::tests::source_watch_startup_releases_the_first_program_only_after_replacement -- --exact`.
- [ ] 2.2 Check the native plugin host with `cargo check --locked --offline -j 2 -p wang-host --lib` in an approved build group.
- [ ] 2.3 Run `openspec validate release-watch-startup-programs --strict` and `openspec validate hot-reload-modules --type spec --strict`.
