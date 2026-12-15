# Single Windows group (pending)

Use only a newly matched candidate on physical Foshan. Follow the workspace's pre-enrolled Windows Job runner, no elevated process, no old binary or opt-in. Pin the clean detached revision, tree, the six physical Types inputs and embedded marker, unchanged three companions, CLI executable and its dependency file. Reuse a combined build if these inputs match; otherwise, once approved, use just:

```text
pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly
cargo build --locked --offline -j 2 -p wang-cli --bin wang
```

Build deadlines are 120 and 420 seconds. Default debug level zero. Each image starts inside an owned kill-on-close Job; record process id and start time, stdout bytes, stderr, exit and both EOFs. In a finally block wait and clean only members of that Job and verify zero active processes. Use fresh child homes and scratch, remove inherited WANG_* overrides, no network. Keep the first failure and stop without repeating successful groups.

## One configuration consumer

Stage [the unchanged candidate fixture](../../../tests/fixtures/yaml-quoted-scalars.wang) as main.wang in private scratch. Compile the archive and native image once. Require the wanglib/1 ABI 2 entry and os only, matching both sources exactly, and bin-aot pack metadata plus an actual AMD64 PE32+ image. Run the cold branch in a new directory with only the archive, no standalone source and a new package home. Source tests including selectors must be complete before moving the private source copy out of the source path. Record source, archive, manifest, image and output digests. Use a 30 s deadline for linking and 20 s otherwise.

```text
wang run main.wang
wang build-lib main.wang -o app.wanglib
wang build main.wang --no-plugins -o native
wang run app.wanglib
<verified native image>
```

No selector: require exit 0, no stderr apart from the ordinary cold install notice and these exact bytes (15 LF-terminated lines, 370 bytes). The middle field is Unicode scalar count, not UTF-16 units. The last is lowercase UTF-8 hex. The literal reference comes from the values, not parser output. Independently encode the expected scalars at the host, including decomposed e + U+0301, four embedded U+0000 and their suffixes, U+2028/U+2029, U+10000 and U+10FFFF. Last two rows are unchanged ordinary JSON controls.

```text
engine:4:77616e67
empty:0:
name:4:e78cabf09f998265cc81
title:10:2020613a2023e59cb0e59bbe2020
tab:3:410942
quote:7:4122425c432f44
end:2:415c
zeros:9:41004200430044005a
wide:3:c3a9e78cabf09f9982
marks:6:c285c2a0e280a8e280a9e280a8e280a9
controls:9:0708090a0b0c0d1b20
edge:8:7fc280dfbfe0a080ed9fbfee8080f0908080f48fbfbf
bom:3:efbbbfe78cabefbbbf
pair:1:f09f9982
nul:3:610062
```

## Controlled failures

Reuse the exact three artifacts. Pass a single selector after `--` for each VM command or as one argument to the PE. The documents are normal UTF-8 Wang strings, not raw process arguments. Require exit 1, **zero stdout bytes**, a language error containing `invalid yaml:` (or `invalid json` for the JSON control), not a compiler error, timeout, assertion, transport failure or crash. Do not require identical diagnostic wording or stack precision between backends.

- Source VM, cold and PE: `open` (multibyte tail with no close), `escaped` (the only candidate close is escaped), `raw` (literal NUL), `surrogates` (two YAML surrogate escapes), `json-high` (unpaired JSON surrogate).
- Same PE only: `suffix` (trailing text), `short` (incomplete hex), `range` (beyond U+10FFFF), `unknown` (unknown escape). Total 19 selected refusal processes, not 27.

```text
wang format tests/fixtures/yaml-quoted-scalars.wang --check
openspec validate validate-native-yaml-quoted-scalars --strict
openspec validate stdlib-serialization --type spec --strict
```

No additional full parser, package or platform sweep. This gate does not certify unquoted YAML numbers and booleans, complete YAML syntax, JSON numbers, other runtime string producers, allocation failure or other platforms.
