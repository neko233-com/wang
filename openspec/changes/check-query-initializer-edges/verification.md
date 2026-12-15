# Focused Windows plan (not run)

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
