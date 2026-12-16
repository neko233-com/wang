# wang-progress

A Wang-written local report tool for [PLAN §0](../../PLAN.md). Give it five human-assessed integer percentages and the formal contract count. It uses weights **22 / 23 / 25 / 10 / 20**. The core figure uses only the first two weights. `total_basis_points` preserves the arithmetic; the two displayed estimates round to whole percentages.

```text
wang run tools/progress -- tools/progress/examples/phase39.json
wang build-bin tools/progress -o build/progress
wang test tools/progress --strict
wang test tools/progress --native --strict
```

Optionally pass a second file, the genuine local Windows Stable receipt for the same full commit. For the ordinary configured filesystem sandbox, put the receipt under the current allowed working directory first; the tool never widens filesystem access. Its case totals are listed separately. The tool checks the receipt's schema, SHA, scope and parity marker. It does **not** authenticate a receipt, hash artifacts, execute tests, or infer progress from successful cases. The promotion gate stays independent. The supplied example describes the already verified phase 39, not the current repository head.

这是纯 Wang 编写的本机进度工具。五个百分比由人按已验证能力估算，测试用例数不进入分母。其余平台进度只能在 Windows 语言和运行时完成后计入。

## Basis-point estimates (v2)

Use `wang-plan-estimate/2` to submit five **integer** scores in 0..10000:
`windows_language_basis_points`, `windows_runtime_basis_points`,
`wang_upper_layers_basis_points`, `windows_quality_basis_points`, and
`other_platform_formal_basis_points`. One basis point is 0.01 percentage
point; 9997 means 99.97%. Keep the full commit and the same two contract
counts. Do not include whole-percent score fields alongside these fields.
The default v1 format and its integer output are unchanged.

```text
wang run tools/progress -- tools/progress/examples/phase116-basis-points.json
```

The example records the human estimates in [W116 PLAN §0](../../PLAN.md).
The `wang-plan-progress/2` report includes raw, exact basis-point ratios
and separate percent strings (nearest, ties up):

- Overall: numerator **791126**, denominator **100** in
  `total_raw_basis_points`; `total_estimate_pct` = `"79.11"` and
  `total_estimate_pct_4dp` = `"79.1126"`.
- Windows core: numerator **449911**, denominator **45** in
  `windows_core_raw_basis_points`; `windows_core_estimate_pct` = `"99.98"`
  and `windows_core_estimate_pct_4dp` = `"99.9802"`. The exact raw percent
  is repeating, not exactly 99.9802%.
- Formal contract counts are **7 / 25**; other formal platform score
  remains **0 basis points**. A receipt, if supplied, is listed separately.

These values report operator estimates. They are not a platform sign-off
or an automatic release gate.
