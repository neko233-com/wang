# Rebuilding a VM bundle on Windows

Baseline: `1c86dcc2160c3a22b43a89ae2eef7778c6915630`, CLI SHA-256 `5A74A1DF376B6D9762BA4FB8B0DFD373E6DC7D5147F7556AC372A3C1FDF05320`, verified before and after. Independent 15-second Windows Jobs all returned 0 and drained; generated executables were measured, not run.

Create sibling packages `first` and `latest`, named after their directories with entry `main.wang`. Write UTF-8 without BOM, LF (including a final LF). The first source has a line containing `// PREVIOUS_DATA: ` followed by 65,536 lowercase a characters, then `fn main() { Io.Println(17); }`. The latest source is `fn main() { Io.Println(42); }`. In each package use absolute paths for the output and runtime:

1. In first: `wang build-bin . --backend vm -o <v1>`.
2. In latest: `wang build-bin . --backend vm -o <direct>`.
3. In latest: `wang build-bin . --backend vm --runtime <v1>/first.exe -o <reused>`.

The pinned plain runtime was 32,055,296 bytes. The first bundle was 32,121,156 bytes. Direct latest was 32,055,601 bytes; reused latest was 32,121,461 bytes. Its extra 65,860 bytes matched the entire previous layer, and `PREVIOUS_DATA:` was present after the runtime prefix.

Acceptance: `openspec validate replace-vm-bundle-payload --strict` and `cargo test --locked --offline -j 2 -p wang-cli --bin wang bundle::tests::`, then repeat the build comparison with one integrated CLI. The two latest outputs must have identical sizes and SHA-256 hashes and no old marker in the appended bytes. Compare within a compiler build: runtime sizes may change between revisions.

Focused result: strict OpenSpec validation passed. The Windows bundle group passed 11/11, with 15 unrelated tests filtered out, none ignored. The private job exited and drained within its deadline and the existing CLI hash stayed unchanged. The unit cases compare exact new bytes for single and double old layers and verify unchanged destinations after invalid inputs without executing them. The integrated CLI comparison is a separate gate.

## Integrated Windows receipt

Code 00cdb56fffbaf51e7fa3a4b80437bc39876e1437, CLI SHA-256 1A151EF2E06692150B48D70DB9673C75A42F46818124DA6F0F678FD026183229. Eleven local bundling tests passed. Three actual build-bin invocations issued inert outputs (none executed). Direct and re-bundled latest executables both were 32,064,313 bytes and SHA-256 E0402EBF33366399B1C813851DC127B059B4ECD353BCF4C11FA73638AB14B1EC. The older payload carried the expected benign marker; the replacement did not. No native bundle format change.
