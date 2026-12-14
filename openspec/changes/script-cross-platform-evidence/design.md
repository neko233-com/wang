## Context
复用脚本 AST 和现有组发现。分离源码与管道数据。
## Goals / Non-Goals
覆盖多种边界和交叉组合，不以重复次数充数，不用容器模拟 Darwin。
## Decisions
以独立公式和 .NET 为预期值；pwsh 编排构建、计时、对拍与 SVG；编译不计入执行时间。
## Risks / Trade-offs
受 SSH 信任、Docker 引擎、目标工具链和操作系统内存计量约束。
