# Typed binary keys: focused Windows x64 verification

## Measured scope

Foshan tested `7eff803dba7b0856089a547892429e88d85a7be8`, tree `dc01a3fb14e9e74d837adf7a9299a50395652337`. This includes the independent initializer status change on top of `a76cebf7ca69bfb9a14ef13f9974abf2e9bdb79e`. The collection code, [fixture](../../../tests/fixtures/binary-collection-keys.wang) and change files were identical to `507c2ad480f930c9501d3527a1cac50b968ccf5f`. The assembled language reference and specification also contain unrelated initialization documentation; their binary-key paragraph and R19 text were preserved.

The [planned checks](validation.md) reused one frozen default compiler. No second build, regenerated C object, old executable or other application was used. The compiler receipt identifies the assembled checkout and the selected Cargo artifact. The package depfile is not a digest of the entire project.

| Input or receipt | SHA-256 |
| --- | --- |
| `crates/wang-aot/src/lib.rs` | `E3478B96DD95E06F390A309761C85ADEAA06581244CFBAD7028023F51D3DCA13` |
| Fixture, 4,746 bytes | `98292592ED792A160E63A01290C050008704DFB5AC3EDAE7E00B5642E01CCACB` |
| Validation plan | `78586D39BD4B934050F854C0167452E7F7A28565DEDC1F3D45AF69F9796F6E86` |
| Shared `wang.exe` | `7D9BE088829DFE883CD058E87F5AB6B9C0AD19FDF68AE3C1477E6867C2DE9602` |
| `wang.d` | `5A6BA117FDC97CA23154EAE98BCE672DECEDB4C51153B87CE810291D2CBCEEB1` |
| Producer `artifacts.json` | `257E8E0BCE67246FBDA460221FB23BC0700503C65CAD94DCA409A36F009E2A5A` |
| Consumer supervisor script | `175DB56AC2BFB40469E10CEB8745D4E661B6C7B5CF56CE09D3FD75387A003505` |
| Consumer `receipts.txt`, 62 entries | `DB7D3A61DC6B54294C6A379BFFBBB98A2FEAFA55069D77911A0BE63041965D7C` |

Before execution the gate recomputed the six-source Types marker `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7` and matched all four exact object byte sequences in the CLI. In particular it used Types `BC3581C61A49BEB5E027EC2A8F64155B7A9C465377DEB40617A86959C1AC972E` and Sync `EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942`; these were existing inputs, not outputs of this change.

## Results

The source VM, isolated archive and direct native process each wrote exactly 22 LF-terminated decimal lines, 62 bytes. Each matched the fixed oracle, not merely the other two runs. Both the buffer and offset-view cases produced `2,11,13,65,66,66,65,66,65,2,17` (one number per line). The equal key updated the existing position; removal and reinsertion gave B, A instead of A, B. The removed original remained visible through old snapshots. Changing it to match B did not merge the two snapshot entries or alter the reinserted copy. The in-process checks also covered duplicate add, short prefixes, equal empty windows and typed read-only access.

| Product | Bytes | SHA-256 |
| --- | ---: | --- |
| Fixed oracle and each actual stdout | 62 | `EBB59479D879CAC2611886C9549BBE74A32F910DCAF601FD6BC738AE8EC3F7D7` |
| ABI 2 `app.wanglib` | 5,163 | `39BD3EFE1F4D6F2989452B8944C3F6CC85491CF8D8524A9FEA052E8619184BF0` |
| AMD64 PE32+ `main.exe` | 24,064 | `EBE27FE2F0B384F42DBB63B5F2469AA0D350A21379E394CD7DA389F0FD323A98` |
| `wang.pack.json` | 2,200 | `6E59DF51B8D1261D839C3971E745988423397E5A66A60F58AE5DBB020DE3808A` |

The archive contained exactly the original entry module. The source copy was moved out of scope, and the cold directory held only the archive. Each execution had its own working directory and fresh Wang home. Only the cold run emitted the expected one-module installation notice. The native manifest reported `bin-aot` with the PE runtime; the executable was launched directly.

The eight pre-enrolled Jobs were source (100012), archive (40172), self-link (88332), cold (60580), native (61684), format check (46060), strict change (55516) and strict language-core (88836). Each exited 0 with both streams drained and no live members before cleanup. The format Job briefly reported one member at process exit and drained naturally. No stop was needed. Both scoped OpenSpec validations reported valid.

The result is limited to these typed, synchronous collection operations. It does not establish a general deterministic mode, a policy for merging mutable keys, erased handle equality, concurrent mutation, cross-platform parity or the 10,000-frame replay gate.
