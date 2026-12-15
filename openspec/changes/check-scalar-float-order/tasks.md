## 1. Scope

- [x] 1.1 核对现有二元配对、取负求值与精度，识别丢失零符号的条件。
- [x] 1.2 只给纯整数负号链补齐浮点上下文，同步规范和语言说明。
- [x] 1.3 加入正反与边界语料；与其他新 CLI 组可共享一次编译。

## 2. Windows x64 targeted verification

- [ ] 2.1 用 `cargo test --locked --offline -j 2 -p wang-cli --test scalar_float_order -- --nocapture --test-threads=1` 或等价合并组核对检查期拒绝、源 VM、冷 ABI 2、默认自链接 PE。
- [ ] 2.2 运行 `openspec validate check-scalar-float-order --strict` 和 `openspec validate type-system-generics --type spec --strict`。
- [ ] 2.3 记录实测版本、结果、进程回收与范围外项目。
