# Focused Windows plan and measured result

Source-only coverage is split into two changes to the program: named
synchronous query edges in the checker and empty byte-buffer defaults in
Cranelift. The checker tests never run rejected source.

~~~powershell
cargo test --locked --offline -j 2 -p wang-core --test global_query_initialization
openspec validate check-query-initializer-edges --strict
openspec validate language-core --type spec --strict
~~~

- Six array queries must reject a direct named callback's premature
  memview read. List and ReadOnlyList also exercise a helper, query and
  further call with the diagnostic at the original initializer. Check the
  read and declaration notes. A held reference, skipped query, no-callback
  Count/First and a same-spelled function in a different module stay valid.
- Copy `tests/f2-global-buffer-query.test.wang` byte for byte to a disposable
  folder as `main.wang`. Use the same new default CLI for all five commands.
  Keep its output directories and fresh per-run homes outside the source
  folder. Launch every command in a pre-enrolled bounded Windows Job.

~~~powershell
wang run main.wang
wang build-lib main.wang -o program.wanglib
wang build main.wang --no-plugins -o native
# Copy only the new archive to an empty folder and set a new WANG_HOME.
# Run the fourth command there and the fifth from the original folder.
wang run program.wanglib
.\native\main.exe
~~~

Check the cold ABI and source bytes, bin-aot manifest, retention evidence,
and actual AMD64 PE. The three executions must exit 0 and print
`0\n0\n1\n1\n3\n` (10 bytes): untouched spare size, retained prior view
size, current payload size, number of present zero bytes and predicate
visits. The source also asserts the optional results and independence
after mutation. Do not execute a rejected query or a pre-fix executable.
No conclusion about other platforms or all possible indirect callers.

## Actual result: Windows x64 MSVC, 2026-12-15

**Passed** on `4659fc7febf7a1e32793d6d662180198aaf6af22`, tree
`001f4971c36ee222c1d96517cecf515dff5fa5c9`. The original plan above
was combined with the [direct async view check](../reject-async-memview/verification.md)
as follows (one shared gate, not two independent builds):

~~~text
cargo test --locked --offline -j 2 -p wang-core --no-run --test global_query_initialization --test async_view_boundary --test f2_imported_window --message-format=json-render-diagnostics
cargo build --locked --offline -j 2 -p wang-cli --bin wang --message-format=json-render-diagnostics
~~~

The first command produced three fresh test executables. Each ran directly
with exact names, `--nocapture --test-threads=1`. Only after all **3 + 4 + 1**
passed did the second command build the default CLI. All four executables
and their dep-info were frozen. Both builds used debug info level 0, one
other Cargo root at admission, and no optional Wang switches.

The three initializer tests passed (PID 108440). `Where`, `Map`, `Any`,
`All`, `Count` and `First` on arrays and two transitive
`List`/`ReadOnlyList` reads produced `E_GLOBAL_INIT_ORDER` at the original
call, with the reader and required declaration notes. The positive check
distinguished a saved reference, a skipped invocation, callback-free
queries and a same-name callback in another module. Invalid inputs were
only checked. This does not establish arbitrary indirect callback analysis.

### Shared consumer procedure

Each sample ran five bounded Jobs with a fresh home and temp per command.
The inputs were copied byte for byte to separate source directories as
`main.wang`. The output paths below stand for independent absolute paths.

~~~text
wang run main.wang
wang build-lib main.wang -o OUT/program.wanglib
wang build-bin main.wang --no-plugins -o OUT/native
wang run program.wanglib
OUT/native/main.exe
~~~

Before step four, the temporary source was moved out of the project and
only the newly produced archive copied to an empty directory. Its ABI was
2, with one entry matching the source text, and the cold copy matched the
original bytes. The pack identified `bin-aot`, the PE runtime retention
record and an actual AMD64 PE. Both cold runs wrote exactly
`[wanglib] installed main v0.1.0 (1 module(s), entry main.wang)\n` to stderr;
all other consumer stderr streams were empty.

For `tests/f2-global-buffer-query.test.wang` the five PIDs were 57800,
52160, 37768, 106868 and 113336. The three program runs returned 0 with
exact stdout `0\n0\n1\n1\n3\n` (10 bytes). The retained early view stayed
empty after the payload changed. The empty spare and present zero were
distinct, and the predicate ran three times.

The shared count was ten healthy consumer Jobs and three strict validations:
`check-query-initializer-edges` (80760), `reject-async-memview` (88836)
and `language-core --type spec` once (89196). Strict stderr was empty.
All 18 Jobs including the two Cargo roots (120488 and 113896) and three
test processes were enrolled before execution, exited 0, reached EOF on
both streams and drained naturally to zero active members before cleanup.
This was not a full suite, cross-platform, Hosted or whole-language gate.

SHA-256:

~~~text
CLI              754846D662A2C68133A27E427F4B11E93B2C49C1F2F8109BCA3B6EE081A48FBD
query test       6AEF9D4DAD5D2820D7742E3DEAAE3505053E8178A10952389B478F583EADA2EB
source           AAB9A1DC4E25A74EBB73E8B5B654EB5A3863A9B181824599F74251BF9A83EC97
archive          BBC8799F9D35405FE071EEA759DCCEA82A457F0EBB2172CEA001DD68600D19C4
pack             DA9FB85B5C29F6ECFBBD3A4683116C723B0C7CDD310AA0ACC7653A28820F7AB3
PE               683B5A727089DAB65226D637BF9DE2EFEC387C29893B942B012D5E8789692053
each stdout      3DF865D9C12D6423965E204F019B039A7E780A4BAC26C2F18906484727765D2A
artifact index   F6501FFD71DD19FCCD8451B9B1862E5CE737DFC968F50AA75265E4A85B6F78C5
shared index     D6A04C1C430C16EF0E099A0350C3FD176B0D8DEE69FDAD2D7E4AFEAA3ADDBE47
~~~
