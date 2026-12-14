## Why

F2 已有局部移动的确定存活检查，但默认借用参数仍可直接返回。使用已有诊断 `E_BORROW_ESCAPE` 补足能静态追踪的函数返回，不引入新语法或运行时生命周期。

## What Changes

- `wang check --ownership` 分析参数与接收者的引用来源，拒绝经过局部赋值、分支、循环、透明投影与特定内置视图操作返回的借用。
- 仍允许独立分配、值复制、参考字段的标量读取；默认检查与 VM/Cranelift 执行路径不变。
- 不将此切片视为字段写入、任意调用、跨线程或 arena 借用的证明。

## Capabilities

### Modified Capabilities

- `gc-free-mode`: 启用限定的借用返回诊断。

## Impact

所有变更位于既有的 ownership 分析、专用正反例及说明。不增加编译器接口、AST 规则、编辑器协议或执行模式。
