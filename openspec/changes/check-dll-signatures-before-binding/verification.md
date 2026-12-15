# DLL admission and callback input checks: Windows x64

Measured on Foshan at `15236aca3eb3eed5b8aafabcee178d11b48b4784`, tree
`38e018626fda22d235efd608b9757f2189838d64`. The declaration and callback
change is `b575d289431e26657ff9c5f22851200fa82c0cc8`; the measured child
adds the separate VM capability gate. All digests below are SHA-256.

## Focused results

One default Rust group (fresh target, dev/test debug information off, no
Wang overrides), **7 passed**, zero failures, no retry. The three warnings
in `reflection.rs` concern unused code. This was not a CLI build.

```text
cargo test --locked --offline -j 2 -p wang-core -p wang-embed --lib --test dll_signatures --test string_lifetime --message-format=json-render-diagnostics -- dll_signature_gate_ callback_string_arguments_and_echo_are_live_through_conversion --test-threads=1
```

| Test | Observed boundary |
| --- | --- |
| `dll_signature_gate_checks_unused_parameters_and_returns_in_a_block` | Nine disallowed types, each as parameter and result; one precise declaration diagnostic per input, including UTF-8 source offsets. |
| `dll_signature_gate_rejects_erased_imports_and_the_first_excess_slot` | Generic import and first argument beyond each of the two limits refused at the expected spans. |
| `dll_signature_gate_accepts_concrete_slots_and_keeps_host_text_separate` | Concrete widths, fourteen slots including eight floats, ptr buffer/view binding and bare string callback checked, not invoked. |
| `ffi::vm_import::tests::dll_signature_gate_d4_refuses_before_provider` | Six supported declarations unavailable on the VM, including both float widths, float results and multi-argument calls. E_FFI_VM_ABI at the declaration before the first provider visit. Wrong count and wrong value also stopped; one valid call reached the inert provider once. No export address was supplied. |
| `dll_signature_gate_win64_real_low_arity_exports` | Real kernel32 VM import adapter: GetCurrentProcessId matched the test process, lstrlenA read an owned NUL-terminated buffer and returned 12, Sleep(0) returned Void. |
| `host::tests::dll_signature_gate_keeps_callback_arguments_separate` | Conversion only: reject an unrepresentable second argument; preserve byte length including embedded NUL and opaque list classification. |
| `callback_string_arguments_and_echo_are_live_through_conversion` | Registered host callback with multiple text arguments; copied echo is valid through conversion. |

No invalid declaration was executed, linked or loaded. The real export test
uses the VM adapter directly, not a Wang program or native compiler. The separate shared
CLI gate for task 2.3 is below. This receipt does not prove
all integer widths on hardware, arbitrary DLL/export agreement, float or
mixed VM calls, raw function-pointer calls, library unloading, lifetime of
external memory or other platforms.

## Identity and collection

The tracked FS was `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183`.
The six Types inputs matched the independent W54 reference (`726e72a2`),
marker `wang_types_input_v1_42a7126b39ca6d6b6eb7f627292535c40f37910b5b8366482c01423fbd6b73cc`,
Types `BFC3352EE880308E0D12D68D3E7868B49A01C66F01E09CF1E659C4B316C09E2F`.
The companion objects were identity checks only. No production asset was
copied, rebuilt or used to link an application.

An initial script draft failed PowerShell parsing before launch. The
corrected gate passed the parser and verified the worktree and inputs. Its
collector stopped **after all seven tests passed** because Cargo emitted
a mixture of slash styles in an artifact path. With the unchanged original
JSON and logs, the continuation canonicalized each path, checked its exact
crate, target, hash subdirectory, regular files and dependency origin, copied
and rehashed four test binaries and their dependency files, then ran only the
three pending strict checks. No test was repeated.

All four processes entered a private Job before execution. Each exited 0,
both streams reached EOF, the root was reaped, and active process count was
zero both at exit and at collection. No forced cleanup.

| Job | PID | Limit | Job record digest |
| --- | ---: | ---: | --- |
| Cargo | 56740 | 300 s | `AE46044DFDDFF169AD19F072BB3755925C1A7346B9CD5D24725C6093F14CEBC8` |
| strict change: check-dll-signatures-before-binding | 66932 | 20 s | `34A04DE7CD85DB353880D597D849FE7695D7A95268F2915E984EFBEE3BA6FE1D` |
| strict spec: ffi-dllimport | 89460 | 20 s | `59EDC3A8832EDAEFE3CA2F8E07357F9E444AB83DE4A3E02FC5390B512FFFB092` |
| strict spec: engine-runtime | 91996 | 20 s | `F69A24FF62DEA20AD0B29B8AD1086713121E179B56AFC3D53B9CB04D81B0D704` |

| Test harness | Executable | Dependency file |
| --- | --- | --- |
| `wang_core-c53bca1528693136` | `D3CDE59836D040A538B119172422E6D988919C4DA91A5D53600A571B95E3C6DE` | `9D7F28617A46D492A3280989130191409B26B0B1EC25C2157B88E6B0B9C2F476` |
| `wang_embed-7fad034e87e31ba3` | `E803637567DE937E94BDDE331E15FF47DDED168DC804C3E3C43D9BDA89C3B4FA` | `6D21C34AB1CB00BC36F43ECFEA800085D07CC03ADB026C39D5FD806E765AF68A` |
| `string_lifetime-f7f19307e293e1a6` | `9DF809515272BD8C405D72B11BF7311714E5D38B676F5B127489C5624D29FBA5` | `5590613B08939FEF792CD2761A938F070E864B684F8D2EDF278560C935C33483` |
| `dll_signatures-8217bf3c41ba19f7` | `3CB0074EFD1653FCFFDE8971D6AD3A8F1045B8F3CFF56BE2A9C82EDF980E1D45` | `5C4C05D44DA5F4711653725CEF8C03BBB1F164D6D53D868698B9A3A65B35805A` |

| Recorded inputs and outputs | Digest |
| --- | --- |
| Gate | `4E22F18C056A3FACC452559FB0E90A035B49A9D389AD89FE82B77F3E7422EDFB` |
| Continuation (collection and strict only) | `F769C7D3A87BE84B4723223193CFBFD33CE7CEE23D6A971356F1800BE4A45837` |
| Inputs | `24B6E16A04277A745EC0D6A07B5ECB6EE413222AE863A7BB6A4E7DA4EE81C554` |
| Cargo stdout | `175A2A0CDFFE8448D63BAC36FB6DFA08A88DF571B4529FA28A1DCE7246B23691` |
| Cargo stderr | `2BDC34BBCB58883758A321E8296F18AEF27F27A8D4D7EBE0FFC258A590ED2474` |
| Observed names | `54D3D24EF0B290022B5CC8A8112A1DBC01E1EE2A88CCA94EEBE931F52BB063A8` |
| Cargo harness records | `7F8046970508AAC2CCB3FC604C246163401679C5713CA84B0D3939F24FCB498B` |
| Test artifact manifest | `54FD288C833C709F1AB1AE56AD2DE2E46A1D25D58BAD0B9EC037DCB86E7519AF` |
| Combined receipt | `964921F8A0BEA39FE1CE0405B82BCD7D45A3B71197E231140DAD4DD8F0F6C85C` |

## Shared CLI control (task 2.3)

Foshan Windows x64, measured separately at `212e00665d1ca9cb1f3512bf0ead4e78c26b49da`, tree
`6320d9a985dd23cf111a3dcb97b83c94dc929490`. The same frozen CLI built and ran the following single-source
package (`abi-low`, version `0.1.0`, entry `src/main.wang`). No Cargo,
strict-check or earlier test group was repeated.

```wang
extern "kernel32.dll" {
    fn GetCurrentProcessId() -> uint32;
    fn Sleep(milliseconds: uint32);
}
fn main() {
    let current = GetCurrentProcessId();
    Assert(current > 0);
    Sleep(0);
    Io.Println(current);
}
```

Each run had a fresh home. The archive was checked for WANGLIB/1 ABI 2
and exactly the original source bytes. The native package selected
`bin-aot`, x86_64-pc-windows-msvc, plugins off, one AMD64 PE32+ image
with zero appended bytes. After both builds, the loose source and manifest
were renamed out of discovery. The cold and image working directories
each started with only the corresponding artifact.

| Command | PID | Observation | Active at exit |
| --- | ---: | --- | ---: |
| `wang run probe` | 101488 | stdout `101488\n` | 0 |
| `wang build-lib probe -o app.wanglib` | 27932 | One module | 0 |
| `wang build probe --no-plugins -o native` | 124532 | `native\abi-low.exe` | 0 |
| `wang run app.wanglib` | 101468 | stdout `101468\n` | 1 |
| `abi-low.exe` | 68872 | stdout `68872\n` | 1 |

All five Jobs were enrolled before execution with a 15 s hard limit each.
All exited 0, both streams reached EOF and each process was reaped.
The last two counts fell to zero before cleanup; no Job needed forced
termination. The three outputs matched their own independently recorded
process IDs, each followed by one LF. Only the cold run wrote stderr,
exactly this line followed by LF:

```text
[wanglib] installed abi-low v0.1.0 (1 module(s), entry src/main.wang)
```

| Artifact | SHA-256 |
| --- | --- |
| Shared CLI | `03030E3DB6B3F903021F8A747AD4E875BC612AE96B39B86FEB78DA951A555FEF` |
| CLI dependency file | `F167E9A98B18781E0357784ECCD74A0DBEDAB56D04C3078AAFDB6F537E8D846A` |
| Types object (also matched embedded bytes) | `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56` |
| Gate | `FDA69578F89F42DB8C10277E27135B906365463751A8546347ABCC88825ED7D6` |
| Input manifest | `E9E20BCAE2DE0A76D5228AC8B9E616B4DCC8A2460ED14903D3B1F2F160C5B378` |
| Wang source | `6629F317D8A7F3C77735D6CAED699285F095DA5A50D2274BFDEAC4F228480DF3` |
| Package manifest | `D7A816AD152E423A76D380940E9468E9BA44E596B274A16B6E14EC97FFC2F9E6` |
| ABI 2 archive | `662F44B5B386E0296B0F48A318E105B239B531FAC63A771884FA1927AAF87772` |
| Win64 image | `8260B4E9479DBB8C5138549F30A36C993BF82AAC95A74B54F55094E1048243D0` |
| Native pack metadata | `8BAA2C50B34D175138398B72EDF4FBA01503EE808516FE8A956AD3A9DCE389E0` |
| Five-Job receipt | `E40E7058E2488785F48F19CC26919B9A08F5B2B88867C1799210922B08D7E39F` |

Types marker: `wang_types_input_v1_98a4f1389098bc3d3ab84f0f8208add14ac07cb204690ff2f97cca201bfa4e98`. This control covers one zero-argument unsigned
result and one single-argument void import, not all representable native
signatures or general cross-platform compatibility.
