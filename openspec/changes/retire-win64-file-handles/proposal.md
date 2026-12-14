## Why

游戏分批读取资源时，旧 Reader 的清理可能晚于下一批打开。Windows x64 自链接程序将槽号直接交给 Wang，槽一复用旧关闭就会作用于新流；句柄又不区分流、读写方向和锁。表满时先打开再关闭多余的系统句柄，不能撤销已发生的截断或创建。

## What Changes

- 对齐 VM 顺序流的生命周期与错误分类，保持现有 JSON 信封和公开入口。
- 分配不复用的正整数标识，打开前预留已有槽位；释放操作区分流和锁。
- 以真实 Wang 调用者对照 VM 和 Windows 自链接程序；只在后者验证并存上限、原文件保留和失败恢复。

## Capabilities

### Modified Capabilities

- `stdlib-fs`：细化 R12-native-files 中 Windows x64 顺序文件句柄的生命周期。

## Impact

只改 `crates/wang-aot/src/runtime_types.c` 的 Windows 文件表与分派、`crates/wang-cli/tests/win64_fs_handles.rs` 和对应 `support/win64_fs_handles.wang`、`docs/fs.md` 与 stdlib-fs 规范。重建 Windows types 对象后重新构建应用，旧 PE 不会自动变化。不改 VM、字节码、路径、能力、锁实现或语言 ABI。
