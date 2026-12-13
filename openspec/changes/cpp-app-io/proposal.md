## Why
订单报表在 C++ 宿主缺少文件发布、诊断与退出原语。旧读取直接打开输入路径，未落实沙箱。

## What Changes
对齐 CLI 用到的文件和进程调用、权限与失败信封；只在引用文件原语时注入适配层。补解释器对存在性查询的读权限检查。

## Capabilities
### Modified Capabilities
- stdlib-fs: 独立 C++ 程序的文件和进程桥接。

## Impact
wang2cpp 模板与发射、解释器 Sys.FsExists、CLI 回归与文档。Wang 库 API 不变。
