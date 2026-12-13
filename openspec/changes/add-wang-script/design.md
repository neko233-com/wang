## Context
复用 lexer 的区间词法、parser 的声明与语句、loader 的依赖解析和 checker 与 VM 的模块门禁。CLI 仅选择源码和管理宿主 I/O。

## Goals / Non-Goals
不改变 run/check、被导入模块、构建钩子或 AOT 语义，不提供 shell 命令别名、自动提权或不可信执行沙箱。

## Decisions
解析 AST 而非拼接源码；脚本级 return 进入 int 入口，无显式返回的裸尾表达式进入 any 入口，宿主仅回显非 void。脚本文件按 *.script.wang 约定可被目录格式化；显式 main 仍按模块解析。--each 顺序逐行运行并复用程序。

## Risks / Trade-offs
模块门禁不隔离宿主权限。--each 中 stdin 留给管道，用户代码不应再次读取 stdin。编辑器语义服务仍以普通模块为准。
