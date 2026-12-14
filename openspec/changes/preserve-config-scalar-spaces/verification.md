# Foshan Windows x64：配置中的 Unicode 空白

基线 `a785a608a9ce3c242d5d950dd219d8a39a3798e0`，只验 E03 中 yamlconfig 的分隔边界和本仓库 order_report 示例，不代表全量、跨平台或完整 YAML 流支持。

## 对照与构建方式

固定 Windows CLI SHA-256 `2E739FB8A8323A8BCB9DA9FF4EA0FDCDF89E42FDF506619A8F410E8673B6DFC5`，核对其中逐字节包含配套旧包 `7FE20C4C48586F5B825B799CCB2E2EBAA54078030E6F9D0086562436740B8D1E`。隔离目录中按版本写入 `yamlconfig.wang`，候选 SHA-256 `E25D905466C3930992735046AF9F41ED2DF8AB83739E1687FA1BBECA2DAC9130`。同一探针分别以 `wang run probe.wang`、`wang build probe.wang --no-plugins -o <out>` 后运行 Win64 PE。旧版只执行此配置解析探针。

```wang
import "yamlconfig.wang" as yamlconfig;

fn main() {
    let cfg = yamlconfig.parse("label: \u{3000}茶\u{3000} # title\nenabled: true\u{00a0}\ncount: 12\u{2009}\nkey\u{00a0}: text");
    Io.Println(Crypto.HexEncode(Json.AsString(Json.Get(cfg, "label")).AsBytes()));
    Io.Println(Json.Type(Json.Get(cfg, "enabled")));
    Io.Println(Json.Type(Json.Get(cfg, "count")));
    Io.Println(Json.Keys(cfg).Contains("key\u{00a0}"));
}
```

旧版两端均为 `e88cb6 / bool / int / false`，候选两端和独立冷归档均为 `e38080e88cb6e38080 / string / string / true`（每项一行）。U+3000、U+00A0、U+2009 留在实际内容中。

## 聚焦复验

复现实验时把源码副本和测试入口放入同一隔离目录：仅将 `import yamlconfig;` 改成上面的相对导入，对示例测试将 `../src/report.wang` 调整为 `report.wang`。示例的 `src/main.wang` 只改 yamlconfig 导入，`src/report.wang` 和 `orders.yaml` 原样复制。没有重建编译器，不能把隔离绑定的结果当成新 CLI 已嵌入候选的证据。重建后的集成 CLI 可直接对仓库原路径执行：

```pwsh
wang format crates/wang-core/stdlib/yamlconfig.wang --check
wang format crates/wang-core/stdlib/tests/yamlconfig.test.wang --check
foreach ($file in 'crates/wang-core/stdlib/tests/yamlconfig.test.wang','examples/order_report/tests/report.test.wang') {
    wang check $file --json
    wang test $file --strict -j 1
    wang test $file --strict --native -j 1
}
wang run examples/order_report/src/main.wang -- examples/order_report/orders.yaml
```

- 格式检查两项通过。两组检查均为 `wang-check/1`、ok、无诊断。VM 与 Win64 PE 各通过配置 17/17（新增 4 项）和示例 5/5，无跳过或不支持。
- 分别把下表中的 Wang 字符串传给 `yamlconfig.parse`，独立执行。VM 和 Win64 PE 均退出 1，诊断含对应行号和原因。

| 输入（Wang 转义） | yamlconfig 诊断 |
|---|---|
| `"key\u{00a0}: a\n'key\u{00a0}': b"` | 第 2 行 duplicate key，保留键尾 U+00A0 |
| `"group:\n\tkey: value"` | 第 2 行 tab indentation |
| `"- \u{3000}a: x\n   b: y"` | 第 2 行 unexpected indentation |
| `" \u{3000}a: x"` | 第 1 行 indented root |

## 候选消费

另把下列源码保存为 `matrix.wang`。本机内存中的合成数据只检查调用方拒绝和 null 结果，不写文件、不访问外部服务。

```wang
import "yamlconfig.wang" as yamlconfig;
import "report.wang" as report;

fn main() {
    let ws = "\u{000b}\u{000c}\u{0085}\u{00a0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}".Split("");
    var i: int32 = 0;
    while (i < ws.Len()) {
        let c = ws[i];
        let key = c + "项" + c;
        let raw = "- " + key + "\t:\ttrue" + c + "\t# ok\n  项: 4.20\n- " + c + "茶" + c;
        let cfg = yamlconfig.parse(raw);
        let exact = yamlconfig.parse_number_text(raw, raw.Len(), 32);
        Assert(exact.ok);
        AssertEq(Json.AsString(Json.Get(cfg, "[0]." + key)), "true" + c);
        AssertEq(Json.AsString(Json.Get(exact.value, "[0]." + key)), "true" + c);
        AssertEq(Json.Type(Json.Get(cfg, "[0].项")), "float");
        AssertEq(Json.AsString(Json.Get(exact.value, "[0].项")), "4.20");
        AssertEq(Json.AsString(Json.Get(cfg, "[1]")), c + "茶" + c);
        AssertEq(Json.AsString(Json.Get(exact.value, "[1]")), c + "茶" + c);
        i += 1;
    }
    Io.Println(i);
    let raw = "currency: CNY\norders:\n  - id: A\u{00a0}\n    status: paid\n    price: '1.00'\n    quantity: 1";
    let none: List<string> = List.New();
    let result = report.summarize(yamlconfig.parse(raw), none);
    Assert(!result.ok);
    AssertEq(result.error, "orders[0]: expected a nonempty string id");
    AssertEq(Json.Type(result.data), "null");
    Io.Println(result.error);
}
```

对 `probe.wang`、`matrix.wang` 和示例 `main.wang` 均验证源码、Win64 PE（核对 MZ、PE、AMD64）和独立冷归档。用 `wang build-lib <file> -o <name>.wanglib`，核对归档内入口、配置包、涉及的 report 模块均逐字等于对应输入。将归档单独复制到新目录，不带源码或旁车，示例另带原始 `orders.yaml`。执行 `wang run <name>.wanglib`，示例附加 `-- orders.yaml`，原生示例直接传 `orders.yaml`。

- 21 种非分隔空白在两种入口下都保留，紧凑行第二列正确；合成数据按期返回 `orders[0]: expected a nonempty string id`。三个入口输出逐字节相同。
- 健康示例按预期输出 CNY 已付 60.17、退款 4.20、净额 55.97，紧凑 JSON 加 LF 共 265 字节，三端 SHA-256 均为 `CD6AA458541CC2F95D0B7F961F6253E5F0965C576DDA7593E5134A2796EBC3B5`。
- 每次 Wang/PE 启动前纳入私有 Job，最长 30 秒执行期限；35 份进程记录均为 active=0，按 PID 与启动时间复核无残留，非零仅 8 次预期错误。仅校验本变更与 `stdlib-serialization` 两项 OpenSpec strict，无 Cargo、远程 CI 或其他平台。
