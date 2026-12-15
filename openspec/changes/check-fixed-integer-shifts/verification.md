## Planned, not yet measured

1. One bounded Windows `cargo test --locked --offline -j2 -p wang-core --test checked_integer_shifts`. Checks the original typed width versus an enlarged destination, exact call and immediate identities, invalid-count and narrowing diagnostics, Math refusal, local shadowing, and unchanged nested generic closing.
2. From the same candidate's single default CLI, use separate owned finite jobs for source run, `build-lib`, `build-bin --no-plugins`, run of the resulting isolated ABI 2 archive with no loose module, and execution of the new real Win64 PE. Healthy `tests/checked-integer-shifts.test.wang` uses runtime parameters and tests once-only input evaluation. Check exact raw LF output below on all three executions and no extra app stderr.
3. Only `openspec validate check-fixed-integer-shifts --strict` and `openspec validate foundation --type spec --strict`.

```text
-128
128
-2
1
32768
-1
2147483648
1
9223372036854775808
1
-1
18446744073709551615
```

Inspect the actual AMD64 PE, raw outputs, and natural owned Job drain. Negative examples stop at checking and nothing from an old binary is executed. No prior arithmetic/Pow/SIMD suites are replayed. This is not dynamic shifts, SIMD shifts, full scalar arithmetic, @Deterministic, or a claim about other targets.

## Actual Windows x64 verification

- **4/4 focused core tests.** At source `c63b5c8a87ba418ab1a60814677429d049b8ae3e` (tree `45011b2b1d7392b73bb4af95fc20b6a00860a74f`), one locked, offline Cargo invocation ran all four cases with zero filtered: original width before widening, binding to the original call and literal, invalid count and input diagnostics, and Math policy with real same-named user-method and nested-generic controls. Cargo PID 46648 exited 0 in 24,088 ms with both streams at EOF and no active Job members at exit or cleanup. It built only the core test; rejected inputs were checked, never executed.
- **One shared CLI and 5/5 healthy jobs.** The actual default CLI came from combined source `8e601d37d704f4800e6c97424692ef7dd8d886e6` (tree `e7f803442fefa37fde3a53763d6cbe94431a379a`). Fresh Cargo output and the three actual unit depfiles tie that binary to the checked core and native paths; the fresh aggregate is additional evidence. The fixture was byte-identical to the pinned source. Its source run, archive creation, default `build-bin --no-plugins`, isolated cold run without loose source, and execution of the actual 9,216-byte AMD64 PE32+ all passed. The archive was ABI 2 with one module and zero links. The source VM, cold archive, and real PE printed the same 12 LF-terminated lines, 82 bytes; the only app stderr was the usual cold archive install banner. The healthy fixture tested signed arithmetic and unsigned logical right shift, low-width left truncation before widening, both legal count boundaries, and once-only evaluation.
- **1/1 dedicated strict.** `openspec validate check-fixed-integer-shifts --strict` passed. All five consumer processes and this strict process entered a separate 30-second Windows Job before execution, exited 0, reached EOF on both streams and reached natural Active 0 before cleanup. Archive creation, cold execution and PE execution briefly reported one active member at root exit; the PE still reported one at EOF, then it retired naturally. No forced termination. The common `foundation --type spec --strict` is **pending on the final combined spec** and was not run here.

| Measured artifact or receipt | SHA-256 |
| --- | --- |
| Core test executable | `BD5CBC4B8785C23DCA0DD82A050EC6460DA3B6B01C93A8302459878D3FFD98CA` |
| Core test depfile | `C2E8D732EB80230BC02331691B95F5DB0AE964310B622D35F8B8BAB9C63C4131` |
| Core artifact index, `shift-core-c63b5c8a87/artifacts.json` | `9C1EC08C94F36C31D711F59091BE5ECA6E7623530FE6F16777C9648FC8715273` |
| Core Job record, `shift-core-c63b5c8a87/shift.json` | `C8EA294BE3657541A9BD8F3D99698D663D081B416996699AF7C45B382DCAED14` |
| Shared actual CLI, `wang.exe` | `2ACA4AA815F7C773CCF3DB224D48A1C8EDAC8947533EFDA8C25409C31DD15038` |
| Shared CLI core unit depfile | `FD182DA1A65CB7CBD437A9DE446DF73FDC01C9FC59D19996DF1607B66FAC7EFC` |
| Shared CLI AOT unit depfile | `EA56069B4A4E0141FE34DE7BFD2091B4A0F71C3CC5581149FA74D9410F2EDF87` |
| Shared CLI unit depfile | `ECDD751832559668AED6CA2158DFC885F947381E5E0481387BDE357CD694B2A2` |
| Shared CLI fresh aggregate depfile | `AF4531BE7938B545DD13CB2274E11BCB742060DE476F8CAB5FA8FE63D95BC4E6` |
| Producer receipt, `shared-range-packed-shifts-8e601d37d7/receipt.json` | `AC3E736B2314FC4081D68B124ABA9D1F3338675C7A1B7A9C2FCEB6D89443E8CA` |
| Unchanged healthy Wang fixture | `0C66218490CD08D10246ECFF4CA1948B1E0771B0B7DC2ADA2F1036EB1527B79A` |
| Same original and isolated ABI 2 archive | `8DB64586B5846A40FE5EB3264AEFC88AAB92046EC0FC6BB1CD9A063C9FFFC870` |
| Native pack manifest | `8BE7A17FE76395DBECC14093A28C0FC3B43FA7CD6D46646BA543146B15541ED8` |
| Executed AMD64 PE32+ image | `69ADE74D691707348A9D5533910B009949B808AD9A92DC824513E06AF56F57B5` |
| Each execution's exact 82-byte stdout | `1A95354B206F1AA6F7C79EB464A8F8DA40FB467E81FCBFD1D4E7E89647A5D760` |
| Five consumer Jobs, `shift-consumer-8e601d37d7/case-result.json` | `3B163F79BC207639B3E08CD8802660C7E7BC616CD8A5FA9EADD0F277F1DB34FE` |
| Dedicated strict, `shift-consumer-8e601d37d7/strict-index.json` | `2A1FCF539D86A574B04B33ED695D494A65610DF7AE5BE6467A3F3DADED19A8EB` |

There was no second CLI build or C runtime object rebuild for this verification. The results cover the documented scalar literal-count subset on Windows, not dynamic counts, vector shifts, annotation eligibility, or the whole P0 numbers contract.
