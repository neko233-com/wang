## Why

F2 的可选所有权检查只扫描循环一次、让内层同名变量覆盖外层状态，并漏掉直接返回已移动变量。已有的单所有者约定需要在控制流中能被可靠检查。

## What Changes

- 为原有局部移动规则检查所有可能入边；返回值也是读取。
- 区分词法绑定、正常分支、循环回边和退出边；只在所有仍能到达使用点的路径重新赋值后接受读取。
- 添加普通类型检查通过、但 `--ownership` 拒绝的程序，以及同一合法语料的 VM/Windows Cranelift 运行测试。

## Capabilities

### Modified Capabilities

- `gc-free-mode`: 补齐已有局部移动的确定存活约定，不增加运行时模式。

## Impact

改动仅在 `ownership.rs`、语言回归用例和规范/文档。CLI opt-in 及 VM/native 执行方式不变。借用逃逸、跨线程、arena、类型擦除和容器别名证明不是本次验收范围。
