# Focused Windows x64 gate (pending)

This is the planned gate, not an execution receipt. Use a fresh isolated candidate and a private Wang home. Start each command in a pre-enrolled Windows Job with a deadline. Retain output bytes, errors, exit status and cleanup evidence. Do not run an old executable, full suites, skipped targets or another platform.

1. Regenerate only Types once with `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly`. Compare the six raw source inputs, embedded marker, new object and unchanged matching FS/Sync/Log companions. Pin one default CLI and its dependency record from `cargo build --locked --offline -j 2 -p wang-cli --bin wang` (isolated target, no opt-ins).
2. Check the two changed Wang files with `wang format --check <file>`. In an isolated staging directory use the exact bytes of [json_paths.test.wang](../../../tests/json_paths.test.wang) for `wang test json_paths.test.wang --strict -j 1` and `wang test json_paths.test.wang --native --strict -j 1`. Require eight tests each, five previous and three new. The new cases are also called by the existing `verify_paths` entrypoint. This gate does not run the wider Rust CLI suite.
3. For the [room checkpoint](../../../tests/fixtures/json-path-spaces.wang), stage the exact file as `main.wang`. Use one `wang build-lib main.wang -o app.wanglib` and one `wang build main.wang --no-plugins -o native`. Require ordinary ABI 2 (entry and os), native `bin-aot` metadata and an actual AMD64 self-linked PE. Pin PE, pack, archive, source and output hashes. No plugin, cached application, fallback or per-selector recompilation.
4. Run the success and diagnostic rows below in each mode: `wang run main.wang`, the PE directly, and `wang run app.wanglib` in a fresh Wang home and separate directory containing only the archive after moving the staged source away. Pass each selector after `--` to `wang run` or directly to the PE. Distinguish any cold-install notice from the application output.
5. Check only `openspec validate align-json-path-index-trim --strict` and `openspec validate stdlib-serialization --strict` with the installed offline tools.

## Independent reference

The bracket tests use the fixed Unicode White_Space set from the existing [trim controls](../../../tests/string-unicode-trim.test.wang), not the result of calling Trim. Test the 25 scalars separately on the left and right, then as pairs. Names, lengths, presence and serialized arrays are fixed expectations. U+FEFF, U+200B, NUL, a space between digits and an out-of-range unsigned index do not become valid indices. No normalization of ordinary keys is expected.

With no selector, require exit 0 and the following exact UTF-8 bytes including LF after each line. These rows come from positional edits, not another backend: begin with three entries, replace slot 1, append slot 4 leaving a null at 3, delete slots 1 then 2 of the resulting arrays. The final row is the original snapshot. The fixture also asserts that the original null exists, that slot 3 was missing before the extension and that it exists after the extension.

```text
null:null
{"players":[{"id":"save"},{"id":"new"},{"id":"二号🙂"},null,{"id":"reserve"}]}
二号🙂
{"players":[{"id":"save"},{"id":"二号🙂"},{"id":"reserve"}]}
[{"id":"save"},null,{"id":"二号🙂"}]
```

## Expected errors

Require exit 1, empty stdout and the ordinary language message on stderr for each row. Reject a crash, timeout, parse error or unrelated nonzero exit. No access to external state is needed.

| Selector | Operation | Message |
|---|---|---|
| `depth` | 128 plain tokens plus one padded index | `json set path too deep` |
| `growth` | Padded index 1048576 in an empty array would need 1048577 slots | `json set array growth limit exceeded` |

The diagnostic exits do not expose the post-error tree or prove process memory usage. The gate does not cover all path grammar, numeric conversion, Json.Order, arbitrary input, cross-platform or release acceptance.
