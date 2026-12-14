## Why

局部声明已经必须带初始化表达式，普通 class/struct 构造已经检查所有字段。F2 仍有一个独立缺口：无初始化表达式的 typed global 可声明为 memview 或任务/所有权句柄，实际 VM 中却先得到 Void 占位，并在使用时失败。

## What Changes

- 普通类型检查拒绝没有合法默认值的受影响句柄全局声明，诊断为 `E_GLOBAL_INIT_REQUIRED`。
- 保留已存在的标量/集合默认值及 class/enum 初始化要求。
- 显式初始化仍按原类型规则允许；新增当前支持类型的 VM/Cranelift 正反例。

## Capabilities

### Modified Capabilities

- `language-core`: typed global 必须具有合法的类型默认值或显式初始化。

## Impact

只增加 checker 的默认值检查分支。不新增声明语法，不改变初始化顺序、运行时 ABI 或动态构造。初始化表达式之间的依赖关系、反射构造和整体 F2 完成仍待其他切片验证。
