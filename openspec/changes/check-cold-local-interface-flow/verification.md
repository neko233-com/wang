# Cold local interface reads · Windows x64

Measured source `21fea0682ca5d6a402f1715af286ac22449c5fe3`, tree `39d84b38f1bc0f0ef5ccc5310e13a8f8e5c5b20b`, on `6c63d4dfd40342f22c58cce3980319b800d6770a`.

```
cargo test --locked --offline -j2 -p wang-core --test cold_local_interface_flow --test global_interface_initialization --test global_interface_parameters --test global_interface_store --message-format=json-render-diagnostics -- --test-threads=1
```

19 passed: 5 new local-flow tests, then 4 existing receiver tests, 5 parameter tests and 5 adjacent-store tests. No failures, ignored or filtered tests. The only executed Wang program was the fully initialized fixture; the VM printed `23\n64\n33\n`. The other cases were checker-only. The new controls cover the two branches, zero iteration, exits by break and continue, early return, lexical shadowing and a tracked receiver with an unknown possible value. Rejections pin the initiating call and notes for the actual reader and required global. The three retained groups did not execute their Wang text.

A draft gate script was rejected by PowerShell's syntax preflight before any process was started. The checked replacement had exactly one Cargo invocation, PID 116692, with a 360 s limit. Both preflight samples found one other Cargo root. The independent target was idle and its prior artifacts had already been frozen. The actual group exited 0 with both EOFs and no live process remaining; no Job termination was needed.

## Artifact digests

| Input or artifact | SHA-256 |
|---|---|
| `tests/fixtures/cold-local-interface-flow.wang` | `C1E5B90F88A70AEC0616C03BCDD3BC54CE95D7A41F4502542EFFD32CC5FEE387` |
| `tests/cold_local_interface_flow.rs` | `04397C0E2D2BA9E01C0324F76DB773432D86B4AE812C34455AD8C8921EE98DAE` |
| Test executable, local flow | `E67140A2C9939FDC0BFDCD92A2473BA04B87E1162403464017DB9737EB569070` |
| Dep-info, local flow | `283983DAD1A832C0C6B1FB7FBC0F4F50417D4A1BE7A1CBA2B00EB968D3293D11` |
| Test executable, existing receivers | `0224F54711157F34307013A052ABAE16CADBD00AA0AF40B146D388411C648E4F` |
| Dep-info, existing receivers | `49366898D8ABA38F7845369010BCCADEC68457C935F788DCB912B69592613168` |
| Test executable, incoming parameters | `45D5C71A30AB19B54901EFFC8F050B18AAC16E3360611785FC59E8E80C1A22AC` |
| Dep-info, incoming parameters | `2310F9C9AF0BCAB9513D180732A61862CC06EE73630468FC44B7D6B776A1C3BB` |
| Test executable, adjacent stores | `A3EA22F1A42D09FDF90E5CC67EB326C8463033BC6BBE7DCF220417E0F049397B` |
| Dep-info, adjacent stores | `8A6068C158567B9658243E73E5BD2F3302D359F404C5DA800D68BF5772537720` |
| Cargo stdout | `20BF31FAF0C8C399A1E966B959B36E84AEA2A389525D836D5EBB52529106C6F2` |
| Cargo stderr | `A458F2715E5C03559C3705380A770BE0676306B977F45D75B91E59CD9E17A33F` |
| `cold-local-interface-21fea068/sha256.txt` | `1D20E39E287D2E49DD165E5BD37166353AC7D48F7A2CEB617080737F20059E8F` |

The four executable/dep-info pairs were selected from the actual Cargo compiler-artifact records and their input paths and test sources were checked before freezing.

## Strict OpenSpec selectors

| Selector | PID | Successful stdout SHA-256 |
|---|---:|---|
| `validate check-cold-local-interface-flow --strict` | 87288 | `5F8D967AD9A2E11BE1A100F5EA81B5314012A5BC20648058330BF3F5D503F293` |
| `validate language-core --type spec --strict` | 120468 | `C466F6E4107F2C250BC78619C88F105C2388FCF03CC4777C44A822912F97316F` |

Both offline validations exited 0 within their 20 s limits and wrote no stderr. All three Jobs used pre-resume enrollment, complete streams and natural ActiveProcesses = 0. SHA-256 of `cold-local-interface-strict-21fea068/sha256.txt`: `BCD6D9AEF713AE8DDABDB8A2B6FEF818311FDAADB29A25E056858AF491A5D5BF`.

This checks dependency readiness for a tracked local dispatch, not dynamic calls outside that proof or full nullability. The focused checker and VM pass above did not include CLI, archive, PE, reflection or host execution.

## Measured consumers on the combined Windows candidate

Combined source `dd9ab5c51c3ecba12595aedafb73c23c7d5a69c5`, tree `47fba27a94b486774d28b1bfd0933fbeede17f82`. The twelve N5 paths match the independently checked source and receipt. The shared Cargo producer reported a fresh default `wang` binary and fresh core/AOT units. The aggregate dep-info was stale or incomplete and was not accepted as evidence; the consumer preflight matched the actual units, Cargo compiler-artifact records and frozen runtime objects instead.

Only the same healthy fixture was copied as `main.wang`. The five invocations were:

1. `wang run main.wang` (source VM).
2. `wang build-lib main.wang -o program.wanglib`.
3. `wang build-bin main.wang --no-plugins -o native` (self-linked Windows AMD64 PE).
4. `wang run program.wanglib` from a new directory containing only the byte-identical archive. Its `wanglib/1` ABI was 2, with a single `main.wang` module carrying the exact source and no external links.
5. The linked `main.exe` from a distinct directory containing only the executable, with no external compiler override or plugin.

All five exited 0 within the 20 s budgets (30 s for link), with both EOFs and no forced stop. The PE briefly had one Job member at root exit; it reached natural ActiveProcesses = 0 before cleanup. Source, cold and PE each emitted the same nine stdout bytes `23\n64\n33\n`. Only the cold run had stderr, exactly `[wanglib] installed main v0.1.0 (1 module(s), entry main.wang)\n`. No checker-only refusal was run, and the original 19 tests and strict selectors were not repeated.

| Frozen input or result | SHA-256 |
|---|---|
| Shared `wang.exe` | `1CA12B11B49A6FE3B3638B974903206A3A4A38A5AC86D25A8CB6F4EFD5167E32` |
| Actual CLI unit `.d` | `ECDD751832559668AED6CA2158DFC885F947381E5E0481387BDE357CD694B2A2` |
| Actual core unit `.d` | `7E577FB480DD6C8D87485A63453EFB37C755E887672C80C324B1F5713A2D196B` |
| Actual AOT unit `.d` | `76B283A5B2921F0766E9BB122911FE64B515F27EDBCFCCBA3425AEADFBCCD6A1` |
| Producer artifact map | `C3087563AA2EABF4AC6133E55932B111A94DC416A742D29515AA5CF69DA24EFE` |
| Partial producer receipt (unit provenance only) | `D29328E7BC8FDAF159BF8B510929058E4AE8E2D6F7209E5160239B5AB24A6EB8` |
| Original and isolated ABI 2 archive | `B6F27F2FE480C014B96DABDC541E0CB577888B93FB9DFFAF2F492AC96F4168EF` |
| Linked and executed `main.exe` | `B3971AFE0EA21DDE7B1A831C5BF0DFFA151F2F7B4AF258F75A65FA5F3FC3A603` |
| Native pack manifest | `4C6ED8A7CB0A5595BA592EA98166FDA72D17FA9E3572731189B76DEE341EB903` |
| Each execution's exact stdout | `8137605D3D5E59454666CA0DF1902C7EF3CEB7A61C632FAF28F1203A6EECE790` |
| Cold stderr | `E7D3515F7FAA0A7FDF779314405B9E8243DB6045C2D9A13818F80EF279927825` |
| Consumer harness using actual unit deps | `41A1E2EF3386C52691F6A4FF6598582174B0C7D88E56D8739346EE9CA42D700E` |
| `cold-local-interface-accept-dd9ab5c51c/sha256.txt` | `EB3F815C237F5BFC6BB733E8B3BCD2B97FCBFF1BC365AFA7200CBA264750A256` |

This extends evidence to the supported healthy local-interface dispatch on Windows, not to arbitrary dynamic initialization effects, reflection, host APIs or all nullability.
