## Focused Windows evidence

Run `cargo test --locked --offline -p wang-cli --test watch_archive` in the local Windows x64 MSVC shell.

- Baseline `bc1e09e`: the new test failed on the archived compatible scalar candidate because the observer printed `[wanglib] unload old + install new` before initialization rejected it.
- With the fix: 2/2 real CLI subprocess tests passed. The failed initializer mutated only the staged scalar and then signaled its regular startup error; no install notice appeared and the old counter kept advancing. A subsequent archive emitted its install notice and restarted main with the live counter in the same PID. The existing content/mtime/schema regression also passed.
- Scope: Windows CLI archive watch. This did not run the consolidated Windows gate and does not assert native plug-in, mobile, or cross-platform behavior.
