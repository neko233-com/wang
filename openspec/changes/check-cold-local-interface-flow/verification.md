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

This checks dependency readiness for a tracked local dispatch, not dynamic calls outside that proof or full nullability. No CLI, archive, PE, reflection or host execution was included.
