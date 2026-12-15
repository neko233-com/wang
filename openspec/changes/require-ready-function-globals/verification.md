# Cold reads of function globals · Windows x64

Measured source `141f4785b23a6c0e741b990db371591701ae5b6e`, tree `c6b3557799fae2d7d4f39c3ca67630d920dabb85`, directly after `a9291689f51d8633a65e311bc1ef8e5bea9cd266`.

## Focused integration

```
cargo test --locked --offline -j2 -p wang-core --test global_function_readiness --message-format=json-render-diagnostics -- --test-threads=1
```

5 passed, 0 failed, ignored or filtered. Only the correctly ordered program was loaded. The VM exposed the earlier global as a real function value with the entry module identity and name `positive`. Its synchronous helper returned `2` from `[0, 1, 2]` using `Count(predicate)`.

The four remaining cases ran only the checker:

- Copying the unready slot through a second helper and passing a later mutable slot to an empty query each reported one `E_GLOBAL_INIT_ORDER`. Both checks pinned the initiating call's span and the reader and declaration locations.
- An earlier stored function was held without invocation. A short-circuited operand and a shadowing local did not read the later global.
- An untyped direct forward reference retained `E_GLOBAL_INFERENCE` at the identifier.

The checker now requires the function **value** before use. This does not establish a dynamic call target or prove native callback support, hot migration, or complete definite assignment.

## Receipts

All three Jobs were enrolled before resume, reached actual exit 0, completed stdout and stderr and reached natural ActiveProcesses = 0. The single Cargo invocation (PID 6296, 360 s limit) reused an idle private cache after verifying the earlier evidence; both physical preflights found zero other Cargo roots. The test image and dep-info came from the fresh compiler artifact for this exact test.

| Input or output | SHA-256 |
|---|---|
| `checker/initialization.rs` | `B9101EC1F9932F1CFFE31B42D172903E5049937D2CEC04496960E460D2837B45` |
| `tests/global_function_readiness.rs` | `B69B6A36FC20D720A3095BF1CCB8027122D6B6816C0C2FC04FD732494028F45D` |
| Test executable | `7882EA782CF558B33548AF2487B0379B49990ED6407168D483C40AEF07A08A2A` |
| Dep-info | `002C62D3F71B5014E20247387C0B3B1966689ECE8CD5FA5753E19A532D5F7860` |
| Cargo stdout | `E4E8F3905E1620F1C0FDAF9C22ADE1C80073D12F0027AE88E92C3044B04FBCF8` |
| Cargo stderr | `6D65DE46F23E81AAD6F610DBB96BE7A18BC06A89D2543768D9E7E7C5533B41B3` |
| `function-readiness-141f4785/sha256.txt` | `AA0FEA43B75EE26CF49D78DDBF673ABECFC05B5683470CCB558F8EBA139C0C46` |
| `openspec validate require-ready-function-globals --strict` stdout (PID 55216) | `25CB777B15A3FBB69511B9D7C7300F1AD0A7879D80BA5B90BB59737E52434689` |
| `openspec validate language-core --type spec --strict` stdout (PID 3720) | `C466F6E4107F2C250BC78619C88F105C2388FCF03CC4777C44A822912F97316F` |
| `function-readiness-strict-141f4785/sha256.txt` | `337316F07B9AB5C9295D548372964991A7310F9C12D77F0DED0033A5ADC7A76C` |

Both offline selectors reported valid within their 20 s limits; neither wrote stderr.
