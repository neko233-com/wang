## Source gate

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-resumed-drain/verify-source.ps1`. The script verifies the original full scope digest and rebuilds only its drain projection. It does not execute Wang.

## Focused checks

Use the isolated compiler and `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_scope unit_capacity` for the nested proof and prior observer controls. Test real permits and cold reproof separately. Reject stale sites, altered announcements, wrong wait storage, missing TLS, duplicate delivery and detached calls. Keep the older compiler and default dialect as negative controls.

Use `crates/wang-core/tests/support/typed_unit_scope_drain.wang.txt` on source VM, source-absent cold and default Win64 PE. Require success, empty stderr and exactly the last two original scope lines, each newline terminated:

```text
main-return before scope
scope drained nested frame
```

Bound every process and wait for cleanup. Do not count a full scope migration from this isolated projection.
