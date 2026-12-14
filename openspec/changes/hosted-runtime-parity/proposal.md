## Why
Linux x86_64 musl 原生严格套件仍有七个文件未运行：日志两个、所有权两个、指针三个。仅通过解释器或禁用这些测试无法证明跨平台一致性。

## What Changes
复用 Cranelift 标量、内存、所有权及日志实现，分离宿主平台依赖，扩展失败路径与符号验证。维持静态 Linux 构建，区分原生指针、标量 ABI 与任意动态库加载。

## Capabilities
### Modified Capabilities
- ffi-dllimport: 64 位 POSIX 指针与目标标量调用约定。
- ownership-memory: Linux hosted 整数所有权、弱引用和 arena。
- logging: Linux 过滤、渲染与文件轮换。
- module-trimming: 三类入口按需链接。

## Impact
Wang 编译器和内嵌运行时、Kiri 验证、回归测试和手册。不改变现有 Wang 语法、跨平台发布矩阵或二方库边界。
