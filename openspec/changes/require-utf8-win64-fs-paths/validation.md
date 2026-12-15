# Windows path verification (pending)

Use the same one matching private Types build and sealed default CLI as the [inventory group](../enumerate-win64-walk-components/validation.md). Pin the final combined candidate, not the intermediate narrow-root build. Follow that group's private Job, two-stream capture, timeout and first-failure rules. Do not build twice. Clear WANG_SANDBOX; use a new WANG_HOME per invocation, separate from each child working directory. No elevated permissions, links, deletion, external traffic or shared test cwd.

## One consumer, three real modes

Copy [fs-utf8-paths.wang](../../../tests/fixtures/fs-utf8-paths.wang) byte-for-byte as main.wang. For the source, fresh archive and native runs, make separate short ordinary local working directories ending in `资产🙂` within owned scratch. Under each, make `图集é` (precomposed U+00E9) containing only two plain files, `A.bin` with ASCII `keep` and `菜单🙂.txt` with ASCII `asset`, no BOM or newline. No .wang-tmp exists initially. Pass the cwd as the actual child working directory using wide host APIs, not a terminal code-page path.

```text
wang run main.wang
wang build-lib main.wang -o app.wanglib
wang build main.wang --no-plugins -o native
wang run app.wanglib
<verified native image>
```

Build the two artifacts only once. Check exact entry + fs + os in the wanglib/1 ABI 2 archive. Move the private fixture source out of the source path; start cold with only the archive and inert input tree in its working directory. Run the verified AMD64 PE32+ self-linked bin-aot image itself, not a wrapper. Check real imports GetCurrentDirectoryW, SetCurrentDirectoryW, GetFileAttributesW, CreateDirectoryW, CreateFileW, FindFirstFileW, FindNextFileW and FindClose. Stderr must be empty apart from an ordinary cold install notice.

Read unmodified stdout bytes: six LF-terminated lines. Compare the first two lowercase hex lines to independently encoded UTF-8 of the actual absolute working directory and its `图集é\菜单🙂.txt`. Compare lines three and four to host-enumerated full names of the sole directory and sole zero-length file in .wang-tmp. Require ordinal names `目录🙂-<digits>-<digits>` and `预览é-<digits>-<digits>`. Require empty directory, original two files byte-for-byte and no substitutes. Fifth line: VM and cold require `exact`; PE requires `exact` only on the exact file-code-page round trip of the host asset path, otherwise `unrepresentable` with the checked InvalidPath and unmodified UTF-8 diagnostic path. Determine representability independently under the actual default file API configuration, not a console encoding. Record the exercised branch, not a claim for both. Require final `paths ok`. Do not assert byte-identical output between different scratch names or time-derived identifiers.

## Same image, one ASCII control

Run only the already linked image once more in a fresh short all-ASCII working directory ending in `ascii-control` with exactly `save.txt` = ASCII `old` and `save.txt.tmp-00` = ASCII `kept`. Require `ascii ok` plus LF, no stderr, exit 0. Independently require exactly these two files afterwards, now `saved` and `kept`, no .wang-tmp and no stage. This selects the fixture-only branch for embedded NUL, overlong temp request, unchanged failed test-root installation and an ordinary atomic save with an occupied sibling.

```text
wang format tests/fixtures/fs-utf8-paths.wang --check
openspec validate require-utf8-win64-fs-paths --strict
openspec validate stdlib-fs --type spec --strict
```

Run the shared canonical specification check only once. Retain path/fixture and artifact hashes, host checks, process receipts and any failures. This is not a test of forced OS/allocator failure, alternate code pages, device names, permissions, links, removal, racing files, maximum paths, other platforms or a whole-release gate.
