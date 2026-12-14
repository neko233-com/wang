## 1. 范围与实现

- [x] 1.1 对照现有 VM 流和锁表、Win64 文件分派、fs/io 包及已用信封；限定为 Windows x64 顺序操作。
- [x] 1.2 预留共享槽与非回绕标识，保留系统打开错误；拆分流和锁释放，按完整标识及读写类别查找。
- [x] 1.3 编写 Wang 用例、Windows 私有 Job 测试及用户文档；保留 R12 未覆盖范围。

## 2. Windows 定向验收

- [x] 2.1 在隔离工作树重建 types：`pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly`；使用同源 Windows 运行时对象。
- [x] 2.2 `cargo test --locked --offline -j 2 -p wang-cli --test win64_fs_handles -- --nocapture --test-threads=1`：VM 与自链接 PE 对照别名、读写方向、独立游标、锁类别与 130 次打开；PE 单独核对 64 槽、磁盘原值、打开失败后复用。
- [x] 2.3 `openspec validate retire-win64-file-handles --strict` 和 `openspec validate stdlib-fs --type spec --strict`；记录局部结果和未覆盖边界。

[定向证据](verification.md) 区分四个内部 Job 的正常退出与两次外层构建工具的清理异常；未完成整个 R12。
