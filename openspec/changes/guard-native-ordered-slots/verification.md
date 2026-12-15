# Native ordered slots: focused Windows result

## Measured inputs

The integrated detached source was `dc61c9dee2d906e83d5d7f351669c140cc1002e6`, tree `da99750132b12ef18c27ba5a4d24ae51d9503150`. These observations apply to that source, not to a later documentation commit. [The original gate and oracle](validation.md) (SHA-256 `9E580AB96628C67D9CE909AC4E310E9BD5AE9DDCCEA85B9ADB9FDDCDE2025311`) remain unchanged. The [healthy consumer](../../../tests/fixtures/native-ordered-slots.wang) SHA-256 was `C89D21C4BEFF02E87A152E88144CAA1E4AB1A89D9F6DB23B399631BAC78A25FB`; the [four existing tests](../../../crates/wang-core/stdlib/tests/json_order.test.wang) were `F408F3EFE15535F5AA87D8BD7C45EA29780C980CF5F2BD57F87C1080750973CE`.

One locked offline default AOT unit invocation and one CLI build used two Cargo jobs each, with debug info disabled and no experimental override. No C or COFF rebuild: the four embedded objects matched the pinned files, including Types `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56` with six-input marker `wang_types_input_v1_98a4f1389098bc3d3ab84f0f8208add14ac07cb204690ff2f97cca201bfa4e98`.

| Artifact | SHA-256 |
| --- | --- |
| AOT unit image | `C15BBA0EA11DFEFD040220A914A08188326BB901CD7D22F4A0990C61E5E5F5CE` |
| CLI | `379739B346B7A49837B7C80C8A8C66E5B9C3B6C244E4B4993FCE57007C347208` |
| CLI dependency record | `E14634DC51F258977237B7E29FE9CCC0A6D9D1DD20CD84223D6902138A471689` |
| Build receipt index (23 entries) | `C2DF47911BF5FC781B045C19A070AAFC203DE814998D662DE109F9053A940180` |
| Consumer receipt index (74 entries) | `7A336059148BC50539035188CE56F62EE51ABE46E3D648E6774357A6829C89B4` |

## Observed

- The two build Jobs (PIDs 51344, 67480) succeeded. The three `ordered::tests::` checks and the existing `native_any_string_requires_literal_value_provenance` control passed **4/4**, 76 filtered. The in-memory checks covered refusal of unconverted slot escape in both directions, unknown scalar origins, checked global/field resolution rather than same-name trust, class-only mutable signatures and the missing lowering ticket. No refused program was run.
- The following ten consumer Jobs used the same frozen CLI for all Wang commands. Every one of the twelve Jobs was enrolled before execution, exited zero, reached EOF on both captured streams and naturally had zero active processes before cleanup. No forced stop, second compilation of the CLI or retry was needed.

| Consumer Job | PID | Evidence |
| --- | ---: | --- |
| Strict VM tests | 46328 | 4 passed |
| Strict native tests | 4872 | 4 passed, 0 unsupported |
| Source VM | 86604 | Exact oracle |
| Package | 90392 | ABI 2, one byte-identical entry, 2,066 B |
| Self-link | 49628 | No plugins; bin-aot, AMD64 PE32+, 26,112 B |
| Cold package VM | 124764 | Exact oracle; source moved aside, fresh home, only archive in working directory |
| Direct PE | 111404 | Exact oracle |
| Fixture format check | 53696 | Passed, read-only |
| Strict change validation | 105044 | `guard-native-ordered-slots` valid |
| Strict spec validation | 75276 | `json-order` valid |

The existing tests retained insertion order, replacement/removal, nested arrays/numbers/escapes and the duplicate-key/Unicode/long-string case including checked repeated self-append. The separate consumer checked presence versus absence, nested aliases and typed projections. Its three outputs each matched the fixed 13-line UTF-8 oracle, **135 B** including final LF, SHA-256 `6E552D939EEE679DC12E01BEFFC27D222FDFC4474D951DD2F75702DAEAF57D18`. Only the cold execution reported installation of `main v0.1.0 (1 module(s), entry main.wang)` on stderr.

- Archive SHA-256: `1E894E4EDF1C79EFB27F74ADD11515AFA69DD84A292A4478D4AD3758DA37833C`.
- Native image SHA-256: `8522BF58833E6B259591F10A9D1DC248F906B2C96371C44FA555FB9AA9E0D306`.

## Limits

The result is for the closed native domain, not unrestricted transmission through ordinary maps, arbitrary dynamic values, fields, arrays, returns or calls. Unsupported origins stay compile-time refusals, not a runtime fallback. No malformed-input or non-object error parity, general numeric formatting, unrelated ownership/lifetime observation, other platform or whole string-contract sign-off is inferred.
