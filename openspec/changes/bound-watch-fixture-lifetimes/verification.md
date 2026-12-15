# Focused Windows gate

Pending. Use one offline invocation inside a pre-enrolled outer Job with a finite timeout and independent stdout/stderr drains:

```powershell
cargo test --locked --offline -j2 -p wang-cli --test watch_source --test watch_archive -- --nocapture --test-threads=1 --exact stopping_one_live_watch_drains_its_pipes_and_leaves_the_other_serving same_timestamp_dependency_edit_matches_a_cold_process cli_archive_watch_uses_content_and_keeps_state_through_rejection
openspec validate bound-watch-fixture-lifetimes --strict --no-interactive
openspec validate testing-runner --type spec --strict --no-interactive
```

Require all three names to run. Record each fixture Job's actual exit code, both EOF observations, Active=0 and empty issues. The finite pair must stop only the selected watcher and receive 22 after updating the independent one. The timestamp comparison uses a concurrently live cold control. Archive packing must finish naturally; the incompatible update remains rejected before the last version returns normally. Do not equate the expected stopped watcher's nonzero exit with an outer test timeout, or a missing receipt with a successful stop. No production CLI change, cross-platform result or injected OS failure is certified.
