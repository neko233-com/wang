# D06 Windows packed unwind retention

Foshan Windows x64 MSVC, isolated checkout at `714c750`. The build and the filtered harness ran under separate deadlines; all owned processes exited. Equivalent local commands:

```pwsh
cargo test --locked --offline -j 2 -p wang-aot --lib -- linker::coff::reach::tests:: --test-threads=1
openspec validate trim-dead-packed-unwind-edges --strict
```

**5 passed, 65 filtered out.** The new case serializes five pairs of COFF objects and passes each pair through the production `link_pe32plus` path. It then reads the emitted PE with the object reader and checks the exception directory and matching code/unwind RVAs. Each temporary image is read and removed without being launched.

| Runtime table exposure | User reference | Retained input bytes | Exception bytes | Network bridge, private marker and Winsock |
|---|---|---:|---:|---|
| Local back-edge from the unused feature | None | 20 / 74 | 12 | Absent |
| Global table definition only | None | 20 / 74 | 12 | Absent |
| Global definition | Network function | 74 / 74 | 24 | Present |
| Local back-edge from live feature | Network function | 74 / 74 | 24 | Present |
| Global table definition | Table + 12 | 74 / 74 | 24 | Present |

The retained-input count checks include the complete 74-byte kept-plus-omitted balance. They are **not** executable size savings. Records are originally in reverse function order; the final directory is checked in code order and the external addend is preserved. The other four tests cover associations, private and duplicate symbols, an unreferenced shared table and malformed live relocations.

The fixture supplies its own runtime object. Optional generated log, sync and types runtime objects were absent in this checkout, as reported by the build. No claim about a complete CLI package, production application sizes, hosted linkers or other platforms follows from this group.
