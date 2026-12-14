# Windows x64 VM: adding a live enum field

On Foshan, the focused command below ran on `1928cdb239be13644084284a35e721592b7863a8` with the default production semantics, offline and under a 180-second process deadline. It passed 3 tests with no failures, skips or filters. Cargo exited 0 and was waited; no direct child remained. The integrated source `f670e8fa55ad8898233d4e5ca322d2ceb4183d3f` has byte-identical VM source and tests; the other lane changed the embedded minstd module, which none of these fixtures imports. This is not a second test run on the integrated tree.

```powershell
cargo test --locked --offline -j 2 -p wang-core --test hot_enum_defaults
```

All fixtures use checked in-memory Wang source and the real VM. The three cases cover five committed replacements and fourteen rejected ones, not counting cold loads.

- **Nested aliases:** a room with HP 17 gains a session. Its `@default(member = "Ready")` sets phase 7, not the candidate initializer's 3. After changing the phase, an alias observes 29 and another room stays at 7. The asserted lines are `17, 7, 29, 7`, then `17, 29, 29, 7` after a different default in the next generation.
- **Checked identity:** two imported modules define an enum with the same name. A missing member cannot be filled by its namesake. The valid replacement preserves HP 37 and installs 43. Changing the owner, recycling the code or changing the live member's code fails, even with another valid default. Reordering imports with the original owner succeeds.
- **Recovery:** ten invalid new-field forms, including implicit zero, positional or numeric defaults, duplicate arguments, an unknown member and a non-enum target, fail with `E_HOT_SCHEMA_INCOMPATIBLE` and `room.phase`. A corrected explicit member then commits, producing 37 and 7.

After each rejection the tests check the old checked-program identity and unchanged reload counter before invoking that old program again. They do not run a rejected entry. The feature does not change marked schemas, portable saves, in-flight frame handling, AOT or plugin ABI. No file watcher, whole-repository or other-platform run is implied.
