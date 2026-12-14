# 本机语言验收 · 2026-12-14

- Windows x64 / MSVC Rust 1.100.1；源码基线 `5c9d2ac` 加本变更。CLI SHA256 `00EB89417667FC9CE2B69223F1AA8C3C8A459782F72F5ED1ED95E995F640CA26`。
- `cargo test --locked --offline -p wang-core --test effect_contracts`：7 项通过，含已知整数除数、零/未知除数和浮点有序比较拒绝。
- `wang test tests/effect-numeric.test.wang --strict` 及加 `--native`：同一用例通过。
- `pwsh -NoProfile -File scripts/verify-main.ps1 -Jobs 6 -Stable`：退出 0。VM 串并行、原生各 56,219 项通过；原生无失败、无 unsupported；四项为预期 VM 跳过，两端测试身份一致。
- 不推导一般非零范围或任意浮点值语义，不宣布 Typed IR 与内存重构完成。
