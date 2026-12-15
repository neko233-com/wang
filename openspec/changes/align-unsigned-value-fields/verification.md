# Mixed-layout Windows acceptance

Measured combined source `483666f5169ceb74e08c999b0b6ed05e0ddbf465`, tree `e124c723fef0800b5df6715001b0f232fe5e8c9d`. W59 source `72d63c8fcf82b890cd0bc74de26606cf14d25130`; the integrated source also includes the void-slot checker and separate runtime work. This is neither a cross-platform run nor a full regression pass.

## Shared inputs

The first Windows x64 group ran once with `cargo test --locked --offline -j2 --message-format=json-render-diagnostics -p wang-core --test unsigned_value_layout --test fixed_array_fields --test nested_value_layout --test value_struct --test f2_void_value_slots -- --test-threads=1`. Five exact compiler artifacts and dependency files were identified by Cargo. Passed 22/22 with no ignored, filtered or failed tests: 7 new layout, 2 fixed fields, 3 nested records, 3 prior value records and 7 sibling void-slot controls. W59 owns only the first 15. A single same-cache build used `cargo build --locked --offline -j2 --message-format=json-render-diagnostics -p wang-cli --bin wang`. Debug symbols were disabled. No WANG override during compilation.

SHA-256 (raw files):

| Input/output | SHA-256 |
| --- | --- |
| CLI | `60A5E9A5CBA5ADE72FDA17864F09ABE6FECF693A0833591D4E48D857A8E9A047` |
| CLI dependency file | `C6D62A261EE8DE5066F47B144935210F9BF2A6350D5F4F2EEA99807D9E7A0E4E` |
| Six-input Types marker digest | `e7622bd4659682df74d090511cc697e331730e10d0f3eb80ec609e2f0fdddc9f` |
| Types object | `D36619111F5A91893025BFA585EC3F0A4CBFE74F3964E3A4187E8ED50CE6ECFE` |
| unsigned_value_layout test executable | `42D1F098B4BCAA5E5F872CE94B93A2E0E1309A369F2895F9E1442617B3134BCA` |
| Its dependency file | `FAA43498E21183C6F7CDE30B810B537A1D30A63DE3A9EF5790C2D0CD4FD9FD27` |
| Core Cargo stdout | `259C9244BB792B476C17D0E462FFFC64D5A52D6719392EFFC0CA655BE70788AF` |
| CLI Cargo stdout | `D08EBAD1B2CB23A3C641B7FC8E195B716E68C488EFC7EEF4DCC02CA9F7B6B2E5` |

## What ran

- `tests/checked-uint32-value-words.test.wang` (SHA-256 `88C5987B4341ABE0BDDB3364514E5B73A3A0772B328679EF38CCACA8FF742450`) passed `test --strict -j 1` in the VM, 1/1. Read-only format checked one file, zero changes.
- `layout main.wang --json` returned `wang-layout/1` and the exact size, alignment, type, name and offset of every field in eight records, including both nested-hash links. Vector3 was 12/4 with offsets 0,4,8; MaskRow 12/4 with a uint32 pair at 4; Counter 8/8; Header, Stamp and Frame 16/8 at 0,8. Output SHA-256 `D28F9865E7A8924E43F9F719119A9BECDB7479691C42C9C000D3ECA79B091200`.
- The Rust controls inspect actual VM words for zero internal and tail padding, check the previously pinned flat layout hash, and verify two 12-byte rows consume 24 logical bytes. They reject signed inputs, over-wide values, nonliteral/out-of-range field indices, over-capacity padded layouts, eight-byte packed rows, unproved borrows and reference fields. A separate CLI `check main.wang --json` of LF-normalized `negative.wang.txt` exited 1 with only `E_VALUE_UNSIGNED_INIT` at `-1`, bytes 95..97, 6:42–6:44. No rejected program ran.
- The unmodified positive file copied as `main.wang` ran with `wang run main.wang`. `wang build-lib main.wang -o program.wanglib` produced `wanglib/1` ABI 2 with one entry module and matching source. `wang build main.wang --no-plugins -o native` produced a self-linked Win64 AMD64 PE. After moving the copied source aside, `wang run program.wanglib` ran in an otherwise empty directory with a new home. The verified `main.exe` then ran directly, not via a second native test suite.
- Source, cold package and PE each exited 0 and emitted identical 136-byte output (13 LF-terminated lines), SHA-256 `2CFA088C8130CF2198F4B2852ADE5C1974818BF099C227039317C887970E0A03`. The fixture checks declaration-order effects, unsigned narrowing via explicit cast, narrower arithmetic before widening, nested snapshots, row replacement, the sign bit and both 64-bit halves. PE assertions cover observable values, not direct inspection of native padding bytes.

```text
1234
2147483648
0
4294967295
-2147483648
255
65535
0
4294967295
9223372039021348199
9223372039021348199
18446744073709551615
4294967295
```

| Artifact | SHA-256 |
| --- | --- |
| Archive | `D2A5B764549182D1333ED6C5EE9030C5B4A7269C9B20610986834F0835E791EE` |
| PE | `74B2DC24695DF20937D78D53C46BFAB1D2131F2252AB9858968B7922319A81AC` |
| Pack manifest | `6C6700A06958FFF4EEF050E3FCB56D9C789E481F90F792FA6E90CF2234BA40F2` |

## Specification and cleanup

`align-unsigned-value-fields --strict` passed. The sibling [void change](../reject-void-value-slots/validation.md) then stopped the original sequence at a documentation-length warning. On docs-only `f6c0756e6c8cf5db609c22536dcfdca51833eaa1` the failed change and the remaining foundation, language-core and type-system-generics specifications passed strict validation; no code test, build or successful change was repeated.

All 22 initial Jobs (including the two Cargo Jobs and the failed documentation check) and four separate specification Jobs were enrolled before execution, recorded both stream EOFs and exit codes, then ended at Active=0. Each Cargo Job retired one of its own remaining compiler helpers; the other Jobs had no remaining members. This evidence does not authorize public ABI use, physically addressed eight-byte rows, general arrays, reference fields or destructors.
