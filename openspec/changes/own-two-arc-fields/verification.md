# Two local strong fields: Windows x64 results

**Measured source:** `11ebc055fdb421656470007a970dadec9118a68f`, tree `bc47ab346cea7b6adec1a3dce697c5375ed9b56f`. The focused core group passed 11/11, the generated-code test passed 1/1, and the frozen default CLI and offline specifications passed 12/12 checks. This is a Windows MSVC result for two private, checked owner layouts, not an all-platform or whole-suite run.

## Build history

The first core compilation at `5ce0eebda6f99e8b61abc01d4187fa9e4cd7e86a` (tree `84767883cc4a3db9753f50c5ec26d9dea4c2eeba`) stopped with exit 101. Rust E0308 at `crates/wang-core/src/ir/owned_record.rs:212–216` reported three present projections returned without the required `Option`. **Zero tests ran.** Neither AOT nor the CLI build started. Its logs are separate from those below.

The measured child changed only those three successful arms to `Ok(Some(...))` for Tag, BorrowArc and PairArc. It did not change admission, rejection, fixtures or cleanup. The same isolated target then ran these commands once, in order, with no Wang overrides and debug information disabled for dev/test:

```text
cargo test --locked --offline -j2 --message-format=json-render-diagnostics -p wang-core --test owned_arc_pairs --test owned_local_records -- --test-threads=1
cargo test --locked --offline -j2 --message-format=json-render-diagnostics -p wang-aot --lib -- native_case_tests::paired_owners_roll_back_only_acquired_members_before_the_old_destination --exact --test-threads=1
cargo build --locked --offline -j2 --message-format=json-render-diagnostics -p wang-cli --bin wang
```

- [Pair tests](../../../crates/wang-core/tests/owned_arc_pairs.rs) 5/5 and [tagged controls](../../../crates/wang-core/tests/owned_local_records.rs) 6/6, no skips. Equal-width POD is not interchangeable with either owned layout. The checks cover binding identity, member order, repeated handles, copy, replacement, local exits, forbidden storage and escapes. During the second replacement initializer, a test host observed three distinct allocations through weak handles: strong counts 1, 1 and 2 for the two old fields and the first new field with its lexical source. One recoverable error stopped evaluation. All three weak upgrades subsequently failed.
- [AOT control flow](../../../crates/wang-aot/src/native_case_tests.rs) 1/1, 80 filtered. The assertion followed actual SSA operands and lanes in the generated test-mode function. Numbering allocations 0,1 (old) and 2,3 (new), the copy retained 0,1. Failure at initial acquisition released nothing, then only 0 at the second allocation. Failure before the first replacement acquisition released 1,0,1,0. Failure in the second operand or its allocation released 2,1,0,1,0. Success released 1,0,1,0,3,2: outgoing, saved, then current. The shared exit did not release again. This is a CFG check, **not** execution of a failing native image.
- The CLI was built only after both groups passed. Cargo's compiler-artifact records identified the executable and dependency file for each target. The frozen copies matched the actual outputs.

## Checked program and specifications

The [positive fixture](../../../tests/owned-arc-pair.test.wang) ran unchanged, including when copied as `main.wang`. Reverse-spelled constructors produced declaration-order effects 1,2,3,4. Two fields initialized from one stable Arc took two references, not one. The fixture checked the sequence 1 → 3 → 5 → 5 (self-copy) → 4 → 5 → 1 as well as distinct owners, weak expiration, block exit, continue, break and early return.

| Check | Observed |
| --- | --- |
| 1. `check main.wang --json` on the [LF rejection fixture](../../../tests/fixtures/owned-arc-pair/extract.wang.txt) only | Exit 1 as required. One `E_OWNED_RECORD` on `value.left`, bytes [176,186), 8:19–29. The denied program was never run. |
| 2. `test owned-arc-pair.test.wang --strict -j 1` | 1 passed, 0 skipped, 0 failed. |
| 3. `layout main.wang --json` | `wang-layout/1`, logical `m0::pair` size 16, alignment 8, left/right offsets 0/8. Both `arc<int64>` fields have size/alignment 8/8. |
| 4–6. Source VM, `build-lib`, default `build main.wang --no-plugins -o native` | Source exited 0. One-module `wanglib/1` ABI 2 with matching entry and source. Native manifest: bin-aot, x86_64-pc-windows-msvc, COFF, PE, no plugins. |
| 7–8. Cold VM and standalone PE | The loose source was moved aside. Separate fresh directories contained only the verified archive or only `main.exe` at launch. Both exited 0. |
| 9. `format --check` | 1 checked, 0 formatted. |
| 10–12. Offline OpenSpec `validate --strict` | Change `own-two-arc-fields`, plus `foundation` and `ownership-memory` with `--type spec`: all valid on the measured revision. |

Source, isolated archive and standalone PE each emitted exactly 26 bytes: `1234\npaired owners passed\n` with LF endings. The only nonempty consumer stderr was the normal cold-install line `[wanglib] installed main v0.1.0 (1 module(s), entry main.wang)`. The pair's logical fingerprint was `sha256:2909ad462619fe14ffd7922e8ae80dd16bab37518f515f7fc033762f1234ad2c`. It does not grant permission to expose or serialize handles.

Each bounded process was assigned to its own Job before execution. All process records include both stream EOFs, actual exit and natural final Active=0. The standalone PE's initial count of 1 drained to 0 inside the observation window. No Job required termination. This includes the earlier compilation failure. The three successful Cargo launches saw 0, 1 and 0 other Cargo roots, respectively.

## Raw SHA-256 index

| File or output | SHA-256 |
| --- | --- |
| Corrected owned_record.rs | `67404A0CEE0C016A1DFC1EEC11E2C4E17385B05A77EF20434C7B86383FC49CEB` |
| owned_arc_pairs.rs | `F19178FF7426D6AF50D7A6B4AEE42B1DDB0800BDF4A826BCD01F05A058F57706` |
| Positive fixture | `F8A50AB017782BD4A165E4C56D90D231637972879B052CBB9B110AD1237FD20B` |
| LF rejection fixture | `0775C9188892B56F00AB31D2E425BA26DADA6BD479D9C1A0D93ACA79566C04F2` |
| ABI 2 archive | `D515A10B3EE048AC6513831551FAC33EFEBC32F945EE656CB50C9C7FCF0321BE` |
| Standalone main.exe | `24BBC7F56EDA67E15745F32726BCF88695ECB92B0E4444D6A945C9D934A873A5` |
| Native manifest | `9DCC656F83AC6DC9156E39B191392252B8B46CAB0C4D692530B67159009A1B1F` |
| Each of the three program stdout streams | `094D5F052769BECF3E448F32BF6D371AF6D8B26501B50845708F6C64E3520C30` |
| Cold stderr | `E7D3515F7FAA0A7FDF779314405B9E8243DB6045C2D9A13818F80EF279927825` |
| Rejection JSON | `B331703C803ED113698ABE28B68B3AAFB3E15AD41AED32039FCADE246E79C903` |
| Logical layout JSON | `C0239FE096A39BDC6F4D0C80ABA3CEA38F9C932B98CCBFD988AB66AAE3D8C7AB` |
| Strict VM stdout | `B47E9BD195166DD2E9135C6DFD4CFE39C40D81F706418BC6DCF24854D2A0B9F1` |
| Format stdout | `D15931CF55E3F4EFACAEE1629078BBE6DAE7DE240E403B01EDD242DB5F41E79D` |
| OpenSpec change stdout | `05388D35977B31116BCBDD312E85D0969EAC8E8CE2E143C974133826FAFF38BA` |
| Foundation stdout | `F03661591F1203C00894BC138A3087BC67E189F7FC698AFBC8A85C6439C52F83` |
| Ownership-memory stdout | `E77365BE7FAF37F0588E9209CCF5D767B7D4E5BDBEFA9DAEAB465F7271767D91` |

| Cargo output | Executable SHA-256 | Dependency (.d) SHA-256 |
| --- | --- | --- |
| owned_arc_pairs-29778eea9b44b2a5 | `6D7FC0BEF203711E176314089822F308FE7C21C77C7C1CED9B16FCBE0F611D84` | `25A5FFF245C45BE0B9F6C0D8A6547C1CA55C2CCB5A3735896C2D26222AB3EF6E` |
| owned_local_records-cdd25e286937a0d0 | `E5061FC9383BB91A7A1D615697077706DA18817B2C87492AF8E62D31452F0ACF` | `1F679D070234EADB136C4AAB07C3C6A8FE6F4157011975AE74C8D16376C625A1` |
| wang_aot-f9e1ae16ef663a1f | `28EE5BA8F3B6005A09B15258EF448E96BE6D9EC707A9F02CE69D9515EC8F219E` | `FDE76C693EDEA93B10DC30C8DCBD56AADEA88DFD10C07791CFBE0291C52BA8B0` |
| wang | `161E5ABDBF7B55E872FBBF1DEA78BDF9BC5DB47A7CD857432B5AF8328AC2926A` | `AB607C89C1E9E453530A1FC958EE4A7D574DF0D8EBF7FE87618545973CF0BCDF` |

| Cargo invocation | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- |
| Initial compile, exit 101 | `537EDFCD376F1314E42CF0D5B27173EB1F517634CE20771C4C98AF9AE9724A15` | `2F4FB1C1C218B254E5A88F9FD974606CE4AAF28C1114554435331CBDE0F65DBA` |
| Corrected core | `E195139D7AAAFE313D76209AEEC72CEA5B1F2660C59E28CC45CF8B9075265F09` | `C2185DA78DEB656502E83C78EFAE546B668B4881197E5F28A42E96055F368A62` |
| AOT CFG | `1C9B30DCB8D14EC94046FF60C3B1793571CA3DD432EA3052073E45B11BF1745C` | `6D310DF4839D9516D9F9FDC697B06071987F51BBE58F269F2C52639368B4B517` |
| Default CLI | `7F3E718F70F628037EC47C5230A7E715D10A9B9C3FCC740E05C086051E45CB8F` | `B244157290D8C5FEA21B84D7DAF4E7412A5DDFD3B28897098BB443F4E0DC4753` |

No C source or runtime object was rebuilt. All six ordered Types inputs matched byte for byte. The Types object and CLI each contained exactly one matching marker, `wang_types_input_v1_98a4f1389098bc3d3ab84f0f8208add14ac07cb204690ff2f97cca201bfa4e98`. Sync and Log C sources had the same Git blobs but different working-tree line endings; neither is one of the six inputs. Their existing object hashes were checked independently.

| Runtime object | SHA-256 |
| --- | --- |
| runtime-fs-x64-windows.obj | `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183` |
| runtime-types-x64-windows.obj | `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56` |
| runtime-sync-x64-windows.obj | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` |
| runtime-log-x64-windows.obj | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |

The following digests bind each retained local receipt set. Select top-level files ending in `.started`, `.out`, `.err`, `.exit`, `.result`, `.cleanup`, `.exe` or `.d`. Sort ordinally by basename; hash UTF-8 lines of `basename SPACE uppercase_file_SHA256 LF`, including the last LF. Nested archive and PE hashes are listed above.

| Receipt set | Files | Index SHA-256 |
| --- | ---: | --- |
| First compilation | 6 | `F4B447C43136176EA05508ED334BE33F158D19D02305C4EBF09130A62F25433E` |
| Corrected build and tests | 26 | `3913C62CAC78F27842394B6684AE95B6145F0B60BE66F2D1264E3E7BE9F0695E` |
| Consumers and specs | 72 | `E0B506CAC90D930E5FE36DD1182FB719E05076CF49D04806F8C5400A521F8378` |

## Windows layout boundary

The [mixed-field query and Vector3](../align-unsigned-value-fields/verification.md) verified 12/4/0,4,8, nesting and padding. [Aligned locals](../align-eight-byte-packed-locals/verification.md) checked physical POD storage including eight-byte alignment. [Fixed POD fields](../stride-inline-pod-fields/verification.md) checked inline element stride, nominal identity and constant reads. [Tagged owners](../own-local-arc-records/verification.md) and this pair cover the two supported non-POD layouts. These are complementary measurements, not a repeat of the earlier gates.

The current contract is bounded to logical values up to 16 bytes, fixed POD fields of one to four elements within that limit, and private checked ordinary local owners of shape `(uint32, Arc<int64>)` or `(Arc<int64>, Arc<int64>)`. It does not establish heap object layout, general arrays or arbitrary owners, custom destructors, public ABI storage, cross-thread transfer, cleanup after a fatal Trap, the full memory contract or other platforms.
