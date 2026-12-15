# Immutable query aliases: focused Windows x64 verification

Measured `9dc484026f6d69e9b0846b696f25cf414550e81c`, tree `9d9af7d6b9219eeede25d0ecfa87b2a9e4439117`. This verifies compiler diagnostics only. No Wang alias fixture, rejected initializer, or alias-dependent native program was executed. Mutable or unresolved bindings are not proof of a static target.

## Actual checker gate

The joint build used one fresh debug-info-free Windows target and no network:

```text
cargo test -p wang-core --lib --test global_query_aliases --no-run --locked --offline -j2 --message-format=json-render-diagnostics
```

Cargo reported the exact integration image and depfile. That image ran once with `--test-threads=1 --exact` and all five names below: **5 passed, 0 failed, 0 ignored, 0 filtered out**. The library image separately ran two registry tests for [numeric SoA](../add-numeric-soa-column/verification.md), not additional alias cases.

| Selected test | Evidence from in-memory builds |
|---|---|
| `all_query_methods_follow_an_immutable_local_chain` | Six array queries (Where, Map, Any, All, Count, First), and Count on List and ReadOnlyList: eight refusals. |
| `aliases_capture_the_binding_not_its_future_spelling` | Three further refusals cover copies, local shadowing and restoration on scope exit. |
| `inner_mutable_and_early_exits_do_not_leak_targets` | Two acceptable sources: a rewritten mutable shadow, and disjoint arms with an early return. |
| `references_skipped_queries_and_empty_receivers_are_not_calls` | Two acceptable sources: references alone, short-circuit/false-loop paths, a query with no predicate, and an empty immediate List. |
| `alias_can_read_an_earlier_initialized_global` | An already initialized dependency is allowed for the original and a copy. |

All 11 negative sources required exactly one `E_GLOBAL_INIT_ORDER` spanning the initiating `inspect()` and notes identifying `reads` and the missing valid default for `later`. The five acceptance controls only require successful checking; they do not establish additional VM, native or unresolved-call support.

## Provenance and strict checks

`openspec validate check-immutable-query-aliases --strict` and `openspec validate language-core --type spec --strict` both returned 0 on the measured source. Each ran once within a shared batch of 14. All original jobs used pre-enrollment with bounded waits, dual EOF and natural Active=0. The wrapper returned 1 **after** those results while hashing its own open index. Its fragment was preserved and excluded from a separate read-only index made from the original 91 files; see the [shared receipt](../add-numeric-soa-column/verification.md#scope-and-receipt-integrity). No jobs were relaunched and this documentation delta was not retested.

SHA-256:

```text
CF4BBD311B179C8E85F7A84122D049B54453358F24010A0EE0EFEDAA59C77B22  checker/initialization.rs
1F8738253905CFFF20E9FF23A1468C0E10E86934E7D923108534D52E3A47F971  tests/global_query_aliases.rs
A42CB362610357CFEB5493D43A88F65E7BAE31F975A2BAE45B116FA7E83DB199  global_query_aliases-39ad4e213977340f.exe
7EA1CA33813F263067E0EAB10C6D4E88B64C06967FAEC38F957ADD5DEE2F26D7  global_query_aliases-39ad4e213977340f.d
7EFB552956F178ADBD112C3D1B149F57FA449E9F8BBC01A483DB529416BA18C3  global_query_aliases.out
E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855  global_query_aliases.err
27B1DF9E47D5294AD95134EA410660B6BC7C21E12648BE1DEA7BC550662B1479  global_query_aliases.compiler-artifact.json
63F6E3B3ACD0822EE54D20BE25FBBB4EB305BFD70216928DFA81DEA1A1561BE8  check-immutable-query-aliases.out
C466F6E4107F2C250BC78619C88F105C2388FCF03CC4777C44A822912F97316F  language-core.out
0A49CB90CC56BB901C8871E24841C8F86FE267405CF664782F20C982AA2A9289  shared build index
078A4871E9FCA1DA417BCD3BB8A2462484C609CEA13297CBFF8F8AF649D741CD  independent final index
```

## Original focused plan (standalone alternative, not rerun)

- `cargo test --locked --offline -j 2 -p wang-core --test global_query_aliases`
  checks source in memory only. Require the exact initiating span and reader
  notes for all six methods, each sequence family and shadowed copies.
  Also check an already initialized dependency, discarded references,
  early exits, skipped or empty queries and mutable shadowing.
- `openspec validate check-immutable-query-aliases --strict`
- `openspec validate language-core --type spec --strict`

No rejected source is run. This gate does not demonstrate new VM or native
query support, or complete coverage of unresolved callback identities.
