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
