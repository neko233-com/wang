# Foshan Windows x64：首行 BOM 配置

基线 `ed8d32e257a2d99d327eceb491ea0293a27dfbd3`。仅验证 yamlconfig 单文档子集和未经改动的旧订单调用，不涉及全量、跨平台、正式 Yaml 命名空间或完整 YAML 流。

## 旧版与修复对照

保留旧 CLI，逐字节核对其中包含基线的 yamlconfig.wang（SHA-256 `CCECE11520A3C626F527BE2FCF201D380563637528F13C54451B79E6A0864D05`）。以下两个独立文件分别用 `wang run <file>` 在旧版和候选上执行。

```wang
import yamlconfig;

fn main() {
    let raw = "\u{feff}atlas: hero.png\r\nscale: 1.00";
    let cfg = yamlconfig.parse(raw);
    let exact = yamlconfig.parse_number_text(raw, raw.Len(), 16);
    Io.Println(Json.Has(cfg, "atlas"));
    Io.Println(Json.Has(cfg, "\u{feff}atlas"));
    Io.Println(Json.Has(exact.value, "atlas"));
    Io.Println(Json.Has(exact.value, "\u{feff}atlas"));
    Io.Println(Json.AsString(Json.Get(exact.value, "scale")));
}
```

旧版依次打印 false、true、false、true、1.00。候选打印 true、false、true、false、1.00。键名不再含文档标记，原文数字仍保留精度。

```wang
import yamlconfig;

fn main() {
    yamlconfig.parse("\u{feff}atlas: day.png\r\natlas: night.png");
}
```

旧版静默成功，退出 0。候选按重复键拒绝，退出 1，诊断含 `yamlconfig line 2: duplicate key atlas`。

## 局部验证

- 使用私有本地缓存、dev 无调试信息、关闭增量，`cargo build --locked --offline -p wang-cli --bin wang -j 2`。核对候选 CLI 的新包源码和四个 Windows 运行时对象；候选 SHA-256 `D795CFA5CA1124A53D21A4274C19E77A53579551FD43C2DB7DE4323851DB8CD7`，旧候选快照未变。
- 包源码与 Wang 测试文件 `wang format <file> --check` 通过。配置包测试的 `wang check <file> --json` 返回 wang-check/1、ok、2 个模块且无诊断。
- `wang test crates/wang-core/stdlib/tests/yamlconfig.test.wang --strict -j 1` 和加 `--native` 的版本各 13/13，含新增 4 项：首键读取、标记与首行语法、非首位置数据保留、原始预算拒绝与重试。
- `wang test examples/order_report/tests/report.test.wang --strict -j 1` 和加 `--native` 的版本各 5/5。两个测试组均无失败、跳过或不支持。
- 仅对本变更和 stdlib-serialization 运行 OpenSpec 严格校验。Cargo 期限 420 秒，其他 Wang 入口 40 秒；用自有句柄等待并按 PID 复核 12 份进程日志，只有预期的重复键拒绝返回非零，无残留。
