## Why
独立 C++ 程序只能原子写和读取文本，无法完成目录整理、二进制归档和分块读写；与同源 Wang 在 VM 下的表现分叉。

## What Changes
补齐既有文件系统桥接，保留 Wang 上层和按需注入，不引入新的宿主库或语言语法。

## Capabilities
### Modified Capabilities
- `stdlib-fs`: 规定 C++ 沙箱文件、目录、元信息、遍历与流。

## Impact
仅更改 wang2cpp_fs.hpp、fs 文档和规格及独立 CLI 对照用例；与工作目录车道共用原有路径契约。
