# Native class recovery: Windows result

Measured on Foshan (Windows x64), integrated source `ca9c60c071a70adf64dc4b9afd83e61954326491`, tree `f78a6969f143140bc5fc98961fbff20f81437124`. The class changes from `85cdc90fb1caded7aeb0348f178db3df4948c89b` were compared as exact files or unchanged added/removed lines in the three shared files. The [original plan](validation.md) is preserved, SHA-256 `D6CCD78EB66C535F5BA565ADEE2F9A84D8FBEC4CA4D51DB151ECFDF42EA977BC`.

## Classifier and compiler

The shared build split the planned Rust command into a locked, offline `-j2 -p wang-aot --lib --no-run` build and selection from its Cargo artifact. PID 103852 ran only `tests::native_any_class_requires_exact_constructor_keys` with `--exact --test-threads=1`: **1 passed, 85 filtered out**. Three matching and nine nonmatching cases compare checked definition keys in memory. No rejected Wang input was generated or executed. The test Job reached zero before cleanup after its streams closed. The shared Rust build (PID 61532) and single default CLI build (PID 96708) also reported exit 0, both EOF and zero active members without forced stops.

| Build evidence | SHA-256 |
|---|---|
| wang-aot unit image | `06B10FA9EAB7F65081578E64A75F8371DBDC94954AAA250DB63F289D6D3C7A0C` |
| Unit stdout | `B0415A16D4081341EBAB1ECA8B185C7BD898F3FA216E8CE51F09DDF688749305` |
| Frozen default CLI | `F46868EBDFD69915C574F5E1A3788224E9567EA4E67B07CB122AFBEFD3C6FA94` |
| CLI dependency file | `6012792073F90025071737369D83D6110C7AB63E4B03A359154134F76BB0542B` |
| Unchanged Types object | `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56` |
| Six-input Types marker digest | `98a4f1389098bc3d3ab84f0f8208add14ac07cb204690ff2f97cca201bfa4e98` |

## Ten consumer and specification Jobs

- Only `reflect_new_zeroes_fields_and_field_set_writes` from a byte-identical copy of [the existing suite](../../../examples/tests.test.wang) ran. Strict VM (55620) and strict native (33600) each reported one named success; zero skipped, unsupported or failed. All 25 imported library sources and four runtime objects were matched inside the shared CLI.
- [Positive consumer](../../../tests/fixtures/native-any-class.wang): source VM (122444), archive creation (99536), default self-link without plugins (84284), isolated cold run (123476) and direct AMD64 PE32+ (6012). The archive had one exact source module, ABI 2. Its cold directory initially contained only the archive; the original scratch source had been moved aside. The cold installation notice was the only extra stderr. The three executions matched the fixed six lines in the plan, **24 UTF-8 bytes** including the final LF. The output checks aliases, interface calls, default initialization and mutation of the separate reflected instance.
- Fixture format (91268), strict change (64348) and strict `type-system-generics` specification (106884) passed. All ten Jobs were enrolled before execution, used separate fresh homes and 20–30 second deadlines, returned 0 with both EOF and zero active members at exit. No Job needed termination.

| Consumer evidence | SHA-256 |
|---|---|
| Fixture and archive entry | `C444F1B592587C511832E8F0C3D47975D68024E63A68EC28969D9C3E1C299DF1` |
| Three matching stdout streams | `0ECC5332F1BBF91A390618981C49A79493F062241BFC93CB088F56492C97769F` |
| Archive and isolated copy, 1,004 bytes | `0F4957FE9A7E9A37808F4153D622E25DFD2C19D4C38FA7B00B2F03383221FD06` |
| Native image, 8,192 bytes | `4C5F0B9E53FD09664D0CB819D98BDBF7652B1439E72FCAAEF5B82450E0148ABA` |
| bin-aot manifest | `8CF9CFEA4A12CF6156F9EBDD37B54AA6F9D652B908E9F12FE8F4AE32D89A7F98` |
| Consumer gate | `7BA9925808C845382B0755F47ADD9643E8A44AB30EDC3F819744CE2C9FE38547` |
| Local 74-entry receipt index | `DEF26F4CBC95FB0BAC0708A3718D80518EA86ACF6F07D087EC6AD0578FBCD053` |

This is not general dynamic typing, runtime tagging, cache-hit validation or sign-off for all string producers or other targets. No YAML representation or invalid UTF-8 behavior was tested here.
