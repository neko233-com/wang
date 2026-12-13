## Why
现有子集只拼接文本，无法区分命名包和源文件，也无法建立自举所需的稳定模块顺序。

## What Changes
为纯 Wang 的自举前端增加本地文件导入图、模块内别名与失败诊断。

## Capabilities
### Modified Capabilities
- selfhost-subset: 按拓扑顺序保留源文件 AST 及别名绑定。

## Impact
仅 selfhost、配套测试和文档。宿主编译器、包下载及既有 use 解释语义不变。
