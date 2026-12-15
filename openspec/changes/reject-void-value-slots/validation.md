# Definite values: Windows verification

Source `483666f5169ceb74e08c999b0b6ed05e0ddbf465` includes the checker change `d79e0cc55a91b046ff09172c8707a6c3ddc93642`. The [shared verification](../align-unsigned-value-fields/verification.md) records the single offline Cargo group, actual compiler/Types pins, and cleanup. The seven `f2_void_value_slots` tests all passed in that 22-test group; they are not seven additional runs.

## Checker and script

The tests require exact `E_VOID_VALUE` producer or type spans for invalid declarations, erased or inferred values, ownership and mapping. They also check incomplete construction and return paths, typed Option and match controls, invalid explicit or non-tail script values, and the actual dynamic integer/sequence round trip in the VM. The latter downcast is not a native claim.

`wang check main.wang --json` on this two-line LF input returned 1 and just `E_VOID_VALUE` at `touch()`, bytes 42..49, 2:29–2:36. No rejected source ran.

```wang
fn touch() {}
fn main() { let item: any = touch(); }
```

`wang script -e 'Io.Println("hello")'` returned 0 and emitted exactly `hello` plus LF, with no additional value. Only the synthesized echo tail is exempt. For real storage, separate the no-result statement from a valid value or supported Option.

## Executed fixture

`tests/f2-void-value-slots.test.wang` passed `wang test f2-void-value-slots.test.wang --strict -j 1` in the VM: 3 passed, 0 skipped or failed. Format checked one file and changed none.

With the identical bytes copied as `main.wang`, the following ran once each:

```text
wang run main.wang
wang build-lib main.wang -o program.wanglib
wang build main.wang --no-plugins -o native
wang run program.wanglib
main.exe
```

Cold input was one `wanglib/1` ABI 2 entry with source matching the original; the source copy was moved aside and the archive ran alone in a new directory with a fresh home. The self-linked AMD64 PE ran directly. Its main calls all three controls. No duplicate `--native --strict` suite ran. Source VM, cold VM and PE each exited 0 with identical 19-byte output: `value slots passed` plus LF.

| Artifact | SHA-256 |
| --- | --- |
| Fixture | `86C4DD60BB5D94FF91D37D58B28B845FD86A5FBAB9C3CBEBD8F0CA656334D6B6` |
| Rust test executable | `D0F2CB7FD89D3E65332B614EC0E3320BEBC117251F4E6B69F3AB4232A73932E1` |
| Rust test dependency file | `029DE69EDBF60C8B74A89F96A906B4166406EB09894D5EEA85FDF49792113B86` |
| CLI | `60A5E9A5CBA5ADE72FDA17864F09ABE6FECF693A0833591D4E48D857A8E9A047` |
| Archive | `DD04257AE659331948C809725A1B738B49D9D2B8AAAE57F2AE89D46B10DC066F` |
| PE | `7C5E40FB65B6EAEA58174336DA44BB607B9E7259B6105B85729C77A33337103D` |
| Pack manifest | `4CCE51F451BB17F148E053CB7902A7A3CC4E6B93C30F17A2BC3C5A32748ACDB1` |
| Identical application stdout | `D766A3F2A1D000DC22A835D625240778A98DCFA0F8CC3E53F2E1A0244EBA78A8` |
| Script stdout | `5891B5B522D5DF086D0FF0B110FBD9D21BB4FC7163AF34D08286A2E846F6BE03` |

## Strict documentation boundary

Initial `reject-void-value-slots --strict` exited 1 for a 553-character requirement (stderr SHA-256 `7C37643F9749E8729BBDAEA567574B24561900559B7A8E4AD9E03DAC0CD8071F`). The run stopped there. Docs-only `f6c0756e6c8cf5db609c22536dcfdca51833eaa1` moved examples into the corresponding scenario and preserved the mandatory behavior. The change and the three pending specs (foundation, language-core, type-system-generics) then passed 4/4 using local offline OpenSpec, each in a separate bounded Job with both EOFs, exit 0 and Active=0. The four-check receipt manifest SHA-256 is `A35C7EF3A96B375AB3D56FD402283CC6C60CDB86B7BC2E1D8D3BCD3753EFDA70`. No general nullability, broad dynamic type, all-builtin or cross-target conclusion follows.
