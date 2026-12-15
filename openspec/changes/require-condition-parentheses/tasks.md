## 1. Syntax and examples

- [x] 复用表达式解析，要求整个 `if`、`else if` 和 `while` 条件配对，保留原有守卫、区间和条件类型诊断。
- [x] 更新 R10-stmt、语言参考、破坏性变更说明，添加括号回归测试及短路次数对照。

## 2. Focused verification

- [x] 合入随附源码迁移后，向 `WANG_CONDITION_INVENTORY` 传入本候选树全部受跟踪 `.wang`、`.wang.in`、`.wang.txt` 相对路径清单（UTF-8，每行一条），核对路径总数及其他诊断。
- [x] 仅运行 `cargo test --locked --offline -j 2 -p wang-core --test condition_parentheses --message-format=json-render-diagnostics -- --nocapture --test-threads=1`，核对语法拒绝范围、脚本、格式化和 VM 结果。
- [x] 检查 `tests/parenthesized-conditions.test.wang` 的格式与真实运行结果，核对输出两行 `1112`、`7`。
- [x] 定向验证 `openspec validate require-condition-parentheses --strict` 和 `openspec validate language-core --type spec --strict`。

实测路径和范围见 [verification.md](verification.md)。
