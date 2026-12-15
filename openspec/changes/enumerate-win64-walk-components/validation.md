# Focused Windows gate (pending)

Use the new candidate only. Work on physical Foshan, one pinned private default CLI for this group, no plugin, feature opt-in, prior executable, remote service or other platform. Pin the clean detached HEAD, tree, six physical Types inputs, Windows AMD64 COFF marker, unchanged companions, sealed CLI, dependency file and exact consumer sources. Reuse a combined candidate only if the same measured source files and marker match.

Apply each argument list below with a private deadline runner. Start each image inside an owned kill-on-close Job before execution; capture the PID/start stamp and both streams, wait and clean only that Job in a finally block. Preserve the first failure and do not repeat green groups. Fresh working directories, fresh WANG_HOME and ordinary capabilities only. Deadlines: Types 120 s, Cargo 420 s, link and focused test commands 30 s, other images 20 s. Record final zero active count and any owned compiler auxiliaries separately.

## Build once and check the affected file only

```text
pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly
cargo build --locked --offline -j 2 -p wang-cli --bin wang
wang test fs_walk_inventory.test.wang --strict -j 1
wang test fs_walk_inventory.test.wang --native --strict -j 1
```

Use debug level 0, no more than one other heavy group, and no change to public objects. Pin imports FindFirstFileW, FindNextFileW and FindClose in the actual PE. Stage byte-identical copies of [the three tests](../../../tests/fs_walk_inventory.test.wang) in new working directories. Require three real passes and no skipped or unsupported entries in each mode.

## Independent tree and byte oracle

Copy [the read-only fixture](../../../tests/fixtures/fs-walk-inventory.wang) as `main.wang` for the source run, archive and link. Start each run with a separately created `inventory` tree. File contents are ASCII `asset` with no newline. Use the following literal relative directory and file names plus one depth chain; do not generate names by asking the implementation to walk the tree. Use real UTF-16 Windows filesystem calls in the host, not Wang's caller-path functions.

- Directories: `a`, `a/child`, `b`, `empty`, `levels`, `图集`. Under `levels` create 25 successive directories named `d`, then `last.bin` in the deepest one.
- Other files: `a/child/one.bin`, `a/child/two.bin`, `a/next.bin`, `a/next.meta`, `a-copy.txt`, `a.txt`, `b/first.dat`, `b/second.dat`, `e\u0301.txt` (U+0065 then U+0301), `z-last.dat`, `é.txt` (U+00E9), `图集/二.dat`, `图集/字.dat`, `图集/🙂.bin`, `🙂.txt`.
- Compare against this expected order: `a`, `a/child`, its two files, the two `a/next` files, `a-copy.txt`, `a.txt`, `b`, its two files, `empty`, decomposed e filename, `levels`, its 25 directory prefixes in increasing depth, the final leaf, `z-last.dat`, precomposed é filename, `图集`, its three files in the order above, then `🙂.txt`. Include one LF after **each** name. Require 47 names, 1,101 UTF-8 bytes. Compare all bytes. The fixture also checks empty and absent directories and a second walk while the first result remains live. Check independent inventories before and after; no writes by the consumer.

```text
wang run main.wang
wang build-lib main.wang -o app.wanglib
wang build main.wang --no-plugins -o native
wang run app.wanglib
<verified native image>
```

Require bin-aot/self-link metadata and a real AMD64 PE32+ image. Require wanglib/1, ABI 2, entry plus fs exactly. Move the private source copy out of the source path after linking. In a new directory with only the archive and inert asset tree, no external Wang source or prior package home, load the cold package. Only its ordinary installation notice is permitted on stderr. Record input, archive, manifest, PE and stdout digests.

## Existing script consumer and narrow checks

In another owned directory, copy [the unchanged report script](../../../scripts/wang-source-report.script.wang) and provide only the count inputs `src/a/first.wang`, `src/a/second.wang`, `src/a/tools/report.script.wang`, `src/a/tests/one.test.wang`, `src/b/second.test.wang`, `src/a.wang.txt` and one `leaf.wang` below 26 successive `d` directories under `src`. All inputs are inert comments. Run the actual script once; require `modules=3 scripts=1 tests=2` and LF. This is a script invocation, not an additional native compilation.

```text
wang script wang-source-report.script.wang -- src
wang format tests/fs_walk_inventory.test.wang --check
wang format tests/fixtures/fs-walk-inventory.wang --check
openspec validate enumerate-win64-walk-components --strict
openspec validate stdlib-fs --type spec --strict
```

Use the existing offline OpenSpec installation. No link, permission, concurrent mutation, memory exhaustion, FindNext/FindClose fault injection, maximum-budget tree, whole-path Unicode, removal or non-Windows verification is implied.
