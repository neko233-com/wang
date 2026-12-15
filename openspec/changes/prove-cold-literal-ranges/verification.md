# Windows bounded cold Range verification

Measured source `0407d4904e3dcb673bc04a0704e02bf8aa156e95`, tree `2cf9b8e843eda70703047880d95e7bde8e940cb9`. The gate checked Wang snippets and inspected proof facts; it did not run Wang source, VM, AOT, or the CLI.

## Focused checker gate

```text
cargo test --locked --offline -j2 -p wang-core --lib checker::initialization::root_proof::ranges::tests:: -- --test-threads=1
```

All four passed; 154 unrelated library tests were filtered out:

- The constructive trace takes zero, two or eight iterations as proved, also checks a descending interval and a two-step interval near `int64::MAX`, and preserves the outer Boolean binding when the induction scope ends. It then proves the actual receiver and the false guard in the later cold root.
- A return reached in the loop exits the function without a second iteration or later statements.
- A one-iteration true guard yields one `E_GLOBAL_INIT_ORDER` at `inspect()`, with the actual `NeedsLater.get` reader and `later` declaration; ranking the declaration earlier is accepted.
- An `int32` range, nonliteral bound, reached break or continue, oversize range or exhausted cumulative nested-loop budget does not publish staged writes. The ordinary checker retains its unproved-path policy.

The single job used BeforeExecution, had zero other measured Cargo roots at preflight and entry, exited 0 with both streams at EOF, and reached natural Active=0. The original input and previous N5–N8 frozen receipts were hash-checked before and after. The actual Cargo `Running unittests` image and matching checked-source dependencies were frozen:

| Artifact | SHA-256 |
|---|---|
| `wang_core-2f0902cb067af24b.exe` | `3D0ED413A29D9BBF9927FB276899AFA5179E1668EE88A06659594F72E28DED55` |
| `wang_core-2f0902cb067af24b.d` | `1B99B486E959802CEC2F130D61A84F9950B7588DFDFE4DD366F36B5F4F9010AF` |
| `cold-literal-range-gate-0407d490/gate.ps1` | `740C8FB9F9F0F9E0386ECA155B4C540C3283D2D25B18466C30050586B215CA94` |
| `cold-literal-range-0407d490/sha256.txt` | `DA4FCEE4D8EB88410E48E856EE32922AC35076C9334D5D8561EB8BDA00615688` |

## Scoped specification verification

Original strict run: change passed; canonical `language-core` exited 1 for the length-only warning on `requirements[45]`. Both jobs reached EOF and natural Active=0. The original `cold-literal-range-strict-0407d490/sha256.txt` is preserved at SHA-256 `ED42AF1CF9BEA22C0201810CB5942B9DF6A4DC4B0EC9A468498ECC2396588EDA`.

The docs-only correction retained the original 410-character requirement lead and moved the new Range predicates into its scenario, mirrored in the delta. Exactly two scoped reruns passed: `prove-cold-literal-ranges --strict` and `language-core --type spec --strict`; both returned 0 with both streams at EOF and natural Active=0. `cold-literal-range-strict-docs-0407d490/sha256.txt` is SHA-256 `CE75D5AA5E0E928EDBFF14C1C6FCFA38DD4AA5D1A2DB82F1C81E1A963D93A03A`. No compiler or checker tests were rerun for the docs correction.

This closes only the literal `int64` Range proof. It does not change ordinary loop execution, extend opaque-call analysis, certify an ABI, or close general nullability.
