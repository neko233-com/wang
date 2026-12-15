# Windows verification: explicitly retained children

Measured `e3b8bbee31706509447f9c61f1ed8023e51ec21d` (tree
`4df01d397d51d69d7121a6c16fbaae7509339821`) on Windows x64 MSVC,
2026-12-15. The linked integration test called the C exports on live,
serially owned engines. Only registry entry counts used a Rust accessor
between calls. This did not test a standalone DLL, managed binding or other
platform. ABI version 1 and existing getters are unchanged; older v1 builds
may lack the two new symbols.

```text
cargo test --locked --offline -j 2 -p wang-embed --test nested_handles --message-format=json-render-diagnostics -- --test-threads=1
openspec validate retain-embedded-children --strict
openspec validate embed-value-handles --type spec --strict
```

One fresh target, default features, no Wang overrides, test/dev debuginfo 0.
**4 passed, 0 failed, 0 ignored, 0 filtered out.** Both offline strict checks
passed.

- A Wang inventory yielded a class and two independent references to its
  list. Wang observed the mutation (37) and replacement (99). The older
  reference kept the original value after owner and sibling release.
  Ordinary reads and iteration did not register any new entries.
- Map, set and queue fields remained readable after releasing their owner.
- An explicit sized key with an embedded zero, a NUL-terminated key and the
  NULL/zero empty key selected three distinct values (11, 22 and 33).
- Scalar, JSON, foreign, released and invalid selections left the output
  sentinel unchanged. Across 64 array retain/release cycles the registry
  rose from three to four entries and returned to three each time. Final
  release returned the count to zero. This measures entries, not process RSS.

## Receipt

Group `w61-children-e3b8bbee31`. Each root was enrolled in its own Job
before execution. Cargo PID 23752 exited 0 within 300 s. Both streams reached
EOF before cleanup. After a 3 s grace period only unidentified PID 31136
remained in that Job; only the owned Job was stopped. Both strict checks
(PIDs 118328 and 107672) exited 0 within 20 s each without cleanup. All
roots were waited and all Jobs reached zero active processes. Cargo logged
three wang-core warnings.

| Evidence | SHA-256 |
| --- | --- |
| Test source | `4DD4B4A852733F97C48D01F7B648A9333CED4B875464058781C1FE9C14871A83` |
| AMD64 test executable | `2CC7CED9BF207425F6A63FD270D3A78C554AE0A4AE23FB44A26E3DACF6932A0D` |
| Dependency file | `12E9F10E1B6DC35F91E3490F416212CD7A29F996468DF37138DBCFBD876F6C59` |
| `compiler-artifact.json` | `33FA129AFF23917A8470EBA912F29B8A74CF808E31BCF21980A4C8B9222FC27C` |
| `focused.out` | `BB8DC992A32A48B322FC5E23A6DB0B8CB592AE6E940DBF20F449B951D7B44E8D` |
| `focused.err` | `5188A569C25953B3244D5A97305D7F1FDE2F5AE9107FA0C68A1F6A3CD0DC3A50` |
| `focused.job.json` | `906A698A8E48D9E882E66B97AE1C9EE64D69E27B81A842187BC54DF4828E6FB3` |
