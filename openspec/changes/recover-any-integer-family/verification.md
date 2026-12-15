# Checked integer recovery from `any`: Windows evidence

Foshan, x86-64 Windows, 2026-12-15. Two separate source pins; the compiler tests and the shared CLI were not built from the same checkout.

## Focused compiler and VM checks

`9bcc5972f8a1f248fe7a6b218adcd468f05a7850` (tree `9796a723ff6ee534cf7a9abff10940bc120e55f8`), 8/8 on the first invocation:

```text
cargo test --locked --offline -j2 -p wang-core -p wang-aot --lib --message-format=json-render-diagnostics -- --test-threads=1 any_integer_recovery_ native_any_signed_
```

Core 2/2: mathematical fit and the VM tag of the written target. AOT 6/6: literal aliases, signed and unsigned bounds, high bits, unknown/reassigned origins, written width before widening and the adjacent signed/ordinary-wrap controls. Refusals were checked by pure decisions or compilation, never executed as Wang programs. Compiler warnings were retained. The pre-enrolled Job (PID 86628, 420 s limit) exited 0 in 34,286 ms, both streams reached EOF and active processes reached zero without forced cleanup. The saved executable and dependency-file paths came from Cargo's actual compiler artifacts, not guessed filenames.

## Shared application gate

The shared CLI was built on `2286c3e5b99d23729cef6bbae24350b591fbca24` (tree `28228f433235e935979380610d6f24cbc5af44d3`), which includes the tested change as a parent. The five implementation files, fixture and spec delta were identical to the scoped source above. The consumer reused the frozen CLI, not a second build.

- Staged the 888-byte `tests/fixtures/native-any-integer.wang` as `probe/src/main.wang` with a one-module manifest. Ran `wang run probe`, then `wang build-lib probe -o app.wanglib`.
- Verified the ABI 2 server archive, its only entry and its exact source bytes. Renamed both loose files out of place in the builder; ran `wang run app.wanglib` in a fresh directory containing only that archive, with fresh user, app-data and temp directories. Only this consumer wrote stderr: `[wanglib] installed native-any-integer v0.1.0 (1 module(s), entry src/main.wang)` and LF.
- After cold exit, staged the identical inputs separately for `wang build probe --no-plugins -o native`. Checked `bin-aot`, no appended bytes, the AMD64 PE32+ header and pack metadata; ran the image alone from a separate directory.
- Each program produced exactly `255\n127\n18446744073709551615\n1\n` (31 bytes). This checks ordered comparisons after unsigned-to-signed and signed-to-unsigned recovery, typed-list reads of the recovered results, the high bit of uint64 and unchanged ordinary typed narrowing of 257 to uint8.
- Both `openspec validate recover-any-integer-family --strict` and `openspec validate type-system-generics --type spec --strict` passed.

All seven Jobs enrolled before execution with 15 s limits and both EOFs. Each exited 0 and drained naturally. Active counts for package, cold and PE were briefly 1 at root exit, then 0 before cleanup. No process was forcibly stopped.

## SHA-256

| Item | Digest |
| --- | --- |
| Core test exe | `563A6E6EFC9E1A62DEC99D952B1466752EE572B61BC3A63027CE110CC7F38980` |
| Core test .d | `9A97D4B80ECC90C8E0E5AE2C16240EDD691509BDC37492DA17FE4C6B4931357C` |
| AOT test exe | `BB8C7896DE01BF3E7EB5505EE2F1E20C2F902C171B0A047B0FAD1787E806D3CA` |
| AOT test .d | `D912D112F23103EA7C54956A850D468B7F6EC0DC7533E2DC581AE785E724C484` |
| Shared wang.exe | `F68D106157AD1F9B129D64E8030E584C35655D15C83313F0B6BD6B888424FF8D` |
| Aggregate wang.d | `51CFDC1D47ECC6312A5B1C47E719592376B375E70DCFBD9165757FC7699CEDE1` |
| Fixture / archived module | `795BD45351EA996DB86D4C14428BAF3A9B2C10185084893742A94B695C25543D` |
| Staged wang.toml | `0C3C6B13AABF0C26905F1F2CD3D64506126A7C974775E3B400CB1D02CDAAC9E8` |
| ABI 2 archive | `9653325944C4227D366B72CC53E4C90AC9812DA025C1EA1A984F8074ED4B3589` |
| Cold isolation record | `C0CCBDFE1122F6028671753C2F9401A10CD5761570157346C0F01113B7377BA8` |
| native-any-integer.exe | `79109CD413C247C6ACFFE5033DB6CAE0F70BAC1270D85B1B23C4579A04900F9B` |
| wang.pack.json | `A3BCE3B0EC5721088BCD57C59B8A3D2FE66F65AE4C245606D1ED63FDDEA0F932` |
| Each program stdout | `6BF14FCEC3B10D55AD2A7578941FCEDEC15A3D1F2EB41B7C79D54E7E9E874A36` |
| Cold stderr | `A07EEA6995B7D8C28E2A07C54FAB0DF8BCB8970521AFE93402CE3D3AA8C94439` |
| Consumer gate | `EBF1F0DC95E4D132AE1DD1DEC38B376D9D09E6E0A2FB28EB63121C9A40D28A85` |

| Local evidence bank | receipt.json | artifacts.json |
| --- | --- | --- |
| recover-any-9bcc5972f8 | `895B399615F028F9FAB1821A4F09E47399A3D42A82BC7841951374F8B58807E2` | `F7EEAB15540A80CD818064D1515CF2FEE691E817E6133EB05F5B5BCFF0BFE494` |
| shared-table-any-2286c3e5b9 | `78840F3335F4483DA0910725664322499B2AC4E17C9AEB7FCC46F9DE0F7B4B53` | `6916E38E6643F2199ACBCD480873F9A0F284DA87E7754F27D831F16589B91552` |
| recover-consumer-2286c3e5b9 | `1F67115F2F6EB1267C7921AE90440BF1205D2713BA2C01346253DF52DCFB0542` | `32FFE5079A096663EA543FB6F23EAE57CEC0E6F72FA1812D33D0D34D42D37D72` |

Native acceptance remains limited to checked same-function literal provenance of the right family and range. A typed list consumes an already recovered value; its contents are not provenance. No general recovery of unknown words, floating-point, enum, FFI, ownership, ABI or non-Windows changes are certified here.
