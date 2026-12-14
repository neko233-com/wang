## Why

示例 examples/stdlib_cli.wang 使用 cli.progress。当前 advance 先做有符号加法，只在超过总量时截断。撤回过多会产生负百分比，合法 int64 大计数在计算百分比和填充格数时也可能溢出。现有生成用例只覆盖小计数。

## What Changes

将增减放在有界区间内，百分比和填充格数按真实计数之比分别向下取整，保留已有公开 API、样式和正常输入输出。

## Impact

仅涉及内置 cli.wang、手写 cli.test.wang、docs/cli.md 与 stdlib-cli 规范。本次不改正式 Wang 命令行、参数解析、生成用例、编译器和宿主运行时。
