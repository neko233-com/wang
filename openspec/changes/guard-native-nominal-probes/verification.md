# Focused native nominal probe evidence

2026-12-15, Windows x64 MSVC on Foshan. Source `80011809ae90eb4d3d3477c007a51c2c26dd26ae` was measured in `e7b1a1f74540ca7be79325d62106523add2a768c` (tree `c8381f348cc16f3dd03b02befa72b71d99673126`). The merge retained all 31 disjoint paths from this change, wide literal inference and replay verbatim. These results cover the nominal slice only.

## Compiler and build

One `cargo test --locked --offline -j2 -p wang-aot --lib --message-format=json-render-diagnostics -- reflection::nominal::tests::native_nominal_ --test-threads=1`: **3 passed, 0 failed, 88 filtered**.

- `accepts_constructed_classes_and_same_value_aliases`: the three checked fixture modules compiled in memory.
- `requires_both_constructor_evidence_and_a_literal_declaration`: six native lowering refusals, covering a parameter, a two-class join, a function result, a computed selector, an unknown selector and the VM wildcard.
- `checks_pruning_even_for_a_known_nonmatch`: both source and target pruning produced `E_TRIM_REFLECTION`; disabling the builtin module also refused the operation. None of the refused inputs was linked or run.

The same exclusive warm target then built one default CLI with `cargo build --locked --offline -j2 -p wang-cli --bin wang --message-format=json-render-diagnostics`. Both profiles used zero debug info. The build retained existing warnings (three core and nine AOT); it was not a warning-free or full-suite gate. The aggregate dependency list includes the nominal lowerer, shared resolver and specialization module. All four previously built runtime objects matched the embedded bytes. The six-source Types marker was `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`. No runtime object was rebuilt.

## Real consumers

The isolated package `probe` used name `nominal-probe`, version `0.1.0`, entry `src/main.wang` copied from `tests/fixtures/native-nominal-probe.wang`, and `src/reflect-nominal-probe/{bids,asks}.wang` copied from the sibling fixture directory. They were the three byte-matched files in the ABI 2 `wanglib/1` archive.

1. `wang run probe`; `wang build-lib probe -o app.wanglib`.
2. Rename the three staged sources and manifest out of their original paths. In an empty directory with just the copied archive and a new home, `wang run app.wanglib`. Its sole stderr was `[wanglib] installed nominal-probe v0.1.0 (3 module(s), entry src/main.wang)` plus LF.
3. From a separate fresh copy, `wang build probe --no-plugins -o native`. Check `wang-pack/1`, `bin-aot`, plugins off, Win64 self-link retention, no appended bytes, AMD64 PE32+. Run the copied `nominal-probe.exe` alone.
4. `openspec validate guard-native-nominal-probes --strict` passed.

VM, archive and PE each emitted precisely five bytes `7\n42\n`. The first line came from the single initializer in a proven nonmatching probe. The two identically named orders had different checked roles; their independent interface calls produced 17 + 25. The consumer also checked a reflected default instance of the unique class. No implicit narrowing, dynamic selector, generic instance, allocation-failure path or unknown erased payload was exercised as a native success.

## Local SHA-256 receipts

| Artifact | SHA-256 |
| --- | --- |
| Test executable | `5153A4194E33A2192CD276A9C60B6D087C2F97FE670A1F328A87AA8AF32AE9CA` |
| Test dependencies | `ADC5210E42BB42308B3AAC6E220419800821AAC090802474295EB1BF87CC05A6` |
| CLI | `AF47A61A490E84FEF04C4E9B62CEE20C6A41FD3D40D36E2719E6DFDEB95DC673` |
| Aggregate CLI dependencies | `4F2092000C78CA14A7EA4914157578C54164A2E60D350E89976CAD3DCDA066A9` |
| Compiler receipt | `F2A9FCAB850970297D67A384A823286202F4CCD742D1D92C3B8786B8DB25CCC1` |
| Main source | `C4FAFAA4EC6C8E5333991816A69ECAA6F2D478E58CB144B01581AF9D64A4AEB5` |
| Bid module | `B2C4F05CD8D5AD461BC251CC223ED31C9E2B8D9D844512772ECABA2C19A28A63` |
| Ask module | `407D18F5DF76980A22785760EEB0BC0BB1BF0D2FE63127359AA712123A85B3DD` |
| Archive (1,934 B) | `B9EC23087125D074C32B02FD1CAD9C1A2BE0ABF99E272C7B101BC290E0BF7080` |
| PE (8,192 B) | `E9E2E236EA8EE055BB0A8C2699DEC89B9A8229688FD72916347F1B94F2207F50` |
| Native pack | `3A422ECCEEF834540FE621134DEBB8913FB431613D17AEB3010A352A49B46B10` |
| Each stdout | `B50D7CF6CCCCD845760D2B7182446EFF0DA4F62592DCBF7ADF39DDC0124B33A5` |
| Consumer receipt | `94BC302B2560FDE37670D01902AA8C94A0461CBBA43E19090969A7E2DED3F143` |

Each command was enrolled in its own Job before execution. Cargo had 420 s per invocation; consumers and strict had 15 s each. Both Cargo occupancy checks found zero other heavy roots. All eight roots exited 0 with both streams at EOF. Archive creation, cold execution and PE execution briefly reported one active member at root exit; each reached zero naturally. No forced termination or retries.
