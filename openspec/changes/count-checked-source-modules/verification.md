# Windows pack metadata checks

Foshan baseline `ac5304e21cbf819e65b5132ae22b4c9bc8139373`, CLI SHA-256 `1A151EF2E06692150B48D70DB9673C75A42F46818124DA6F0F678FD026183229`, verified before and after. Three independent Windows Jobs with 15-second deadlines exited 0 and drained; no generated programs ran.

In three isolated directories, set `[package]` name `trace` and entry `main.wang`. Use UTF-8 LF with final newlines, a private empty Wang home, and run `wang build . --mode lib -o trace.wanglib` in each. Compare `trace.pack.json` to the archive header after its eight-byte magic.

| Input | Report before fix | Checked files |
|---|---:|---:|
| `fn main() { Io.Println(42); }` | 2 | 1 |
| Same source, plus `wang.lock` containing `version = 1` | 3 | 1 |
| `import decimal as price; fn main() { Io.Println(price.add("0.1", "0.2")); }` | 2 | 3 |

The first two archives were byte-identical (SHA-256 `BE9F1EA9F7AAC6A803224F5A7831406BF7ACC0EA12A6CAAEAE12D035E806596E`), but their reports differed. The first and third reports were identical despite the extra decimal and bigint sources.

Focused commands: `openspec validate count-checked-source-modules --strict` and `cargo test --locked --offline -j 2 -p wang-cli --bin wang library_profile_tests::`. The integrated CLI should report 1, 1, 3 with byte-identical reports for the first two builds.

Focused result on Foshan: strict validation passed. The assigned library group passed 6/6 (22 unrelated tests filtered out, none ignored). It compares both outputs byte-for-byte with and without a valid empty lock, confirms an invalid lock still blocks publication, and matches archive order and entry ID for the embedded transitive import across both commands. The Job drained to zero and the existing CLI hash stayed unchanged. The integrated CLI comparison is a separate gate.

## Integrated Windows receipt

Code 64adfa73ea96d11c84b23bfa0d375e1a6cc1f009, CLI SHA-256 1CB15B9D405E1E58ED1E37D6876EF835EA9C7396326C64C515DCCFE98B86EA08. Actual build reported counts 1 / 1 / 3. The benign lock/no-lock report pair was byte-identical, as was the archive pair. The checked third archive retained ABI 2 and file order main, decimal, bigint. No archive executed. Scoped profile group passed 6/6 and no new owned Wang process remained.
