# Windows x64：终端标签局部验证

Foshan，基线 `c11030636088a01ddbcc6aa242176cde1e22aa32`。使用冻结的 W19 CLI（SHA-256 `0F1F56E101566FD263C2B5E1F7A33CB27E982AB34DE3BB9FC9277F9D80DE08EE`），已逐字节核对其中的旧版 cli.wang。只验局部源码、冷归档和 Windows x64 PE，未重编编译器，不代表新的内置包嵌入、跨平台或全量签收。

- 基线 cli.wang SHA-256：`A80254243EA224E93A9BBA7E596D5B3BDE8DB6230CF10BD72D02DB639F2CFC34`。
- 候选 cli.wang SHA-256：`D084408CD63979B999606623829D9D834F3886B78BC18A8CBA70BAB2D520460B`。
- 原包和手写测试通过格式检查。显式绑定测试的 `wang-check/1` 零诊断，VM 14/14，原生 14/14，0 unsupported。新增 5 条覆盖光标、叠加样式与链接、截断恢复、左右及居中填充和表格对齐。
- 31 个 CLI / PE 进程均在恢复运行前加入各自 Windows Job，每次期限不超过 30 秒，回执 active=0，按 PID 和启动时间确认无残留。6 次退出 1 均为下述预期拒绝。探针只处理内存中的字符串，输出被重定向；没有向终端直接写控制序列。

## 复现目录

在不同临时目录中放入旧或新 `crates/wang-core/stdlib/cli.wang`，并将以下探针置于同一目录。复制 `crates/wang-core/stdlib/tests/cli.test.wang` 与 `examples/stdlib_cli.wang`，**仅在副本**将 `import cli;` 替换为 `import "cli.wang" as cli;`。防止冻结的 CLI 选回旧内置包。集成后应另以原导入验证嵌入。

## 先红后绿

旧版本只运行这个有限的 `probe.wang`，不运行可能反复追加空格的路径。

```wang
import "cli.wang" as cli;

fn inspect(value: string) {
    let plain = cli.strip_ansi(value);
    Io.Println(ToString(cli.visible_len(value)) + ":" + Crypto.HexEncode(plain.AsBytes()));
}

fn main() {
    inspect(cli.hide_cursor() + "OK" + cli.show_cursor());
    inspect(cli.hyperlink("图集", "https://example.test/a"));
    inspect(cli.red("A") + "\u{001b}[31");
    inspect(cli.bold("茶🙂"));
}
```

| 内容 | 旧 VM / PE | 新 VM / 独档 / PE |
|---|---|---|
| 隐藏光标、OK、显示光标 | 长度 0，空串 | `2:4f4b` |
| 超链接“图集” | 长度 34，含地址和多余符号 | `2:e59bbee99b86` |
| 红色 A 后跟截断 CSI | `1:41` | `5:411b5b3331` |
| 加粗“茶🙂”对照 | `2:e88cb6f09f9982` | `2:e88cb6f09f9982` |

## 截断与 Unicode

`cuts.wang` 枚举 7 个控制标记各自的所有真前缀（包括空前缀），合计 76 个。断言字面恢复、后续新命令识别、补空格和每个完整命令的消除；另验包含 NUL、补充平面字符和组合附加符的标签。

```wang
import "cli.wang" as cli;

fn cuts(control: string) -> int64 {
    var i: int32 = 0;
    while i < control.Len() {
        let prefix = control.Substr(0, i);
        let raw = "A🙂" + prefix;
        Assert(cli.strip_ansi(raw) == raw);
        Assert(cli.visible_len(raw) == 2 + i);
        Assert(cli.strip_ansi(raw + cli.red("茶")) == raw + "茶");
        Assert(cli.pad_right(raw, 3 + i) == raw + " ");
        i += 1;
    }
    Assert(cli.strip_ansi("A🙂" + control + "茶") == "A🙂茶");
    return i as int64;
}

fn main() {
    let e = "\u{001b}";
    var count = cuts(cli.hide_cursor()) + cuts(cli.show_cursor());
    count += cuts(cli.home()) + cuts(cli.move_to(19, 48));
    count += cuts(e + "[38;2;11;12;13m");
    count += cuts(e + "]8;;https://example.test/茶🙂" + e + "\\");
    count += cuts(e + "]8;;" + e + "\\");
    let label = "A\u{0000}🙂e\u{0301}";
    let row = cli.hide_cursor() + cli.hyperlink(cli.bold(label), "https://example.test/a") + cli.show_cursor();
    Assert(cli.visible_len(row) == 5);
    Assert(cli.strip_ansi(row) == label);
    Assert(cli.strip_ansi(cli.center(row, 8)) == " " + label + "  ");
    Io.Println(count);
}
```

## 尺寸拒绝

仅候选运行 `reject.wang`。三种参数在 VM 和 PE 都返回退出码 1 及 `cli: padded text too long`，分别覆盖 UTF-8 额外字节、最大 int64 宽度和原样式字节仍占输出预算。不承诺任意可表示输出均能分配。

```wang
import "cli.wang" as cli;
import os;

fn main() {
    let op = os.args().Get(0);
    var text = "";
    if op == "right" { text = cli.pad_right("茶", 2147483647); }
    if op == "left" { text = cli.pad_left("🙂", 9223372036854775807); }
    if op == "center" { text = cli.center(cli.bold("A"), 2147483647); }
    Io.Println(text.Len());
}
```

## 原示例与复核命令

原版 `examples/stdlib_cli.wang` 的源码 VM 与候选副本的源码 VM、独档冷运行、PE 输出一致。三个候选程序的归档逐文件核对入口及包源码，在仅放相应 .wanglib 的新目录执行，PE 均核对 MZ、PE 签名与 x64 机器类型。下列摘要均为 stdout 的 UTF-8 字节，包含 LF。

| 程序 | 字节数 | SHA-256 |
|---|---:|---|
| probe | 52 | BBF44EEAC8B3E62181738F16B1C7D699980CC31F6DB7E6F19A1A10D81B056B7E |
| cuts | 3 | 461144CCFD56EE3CF0F9A9D80E520C5B872166B23092D5FD838ECBDB46D64DAB |
| stdlib_cli | 187 | F1A82AF5C52D8D2E03C63F07B3FF70F4FEAB9AA2F03953E1A6746EF4B6E28424 |

从副本目录执行。使用 pwsh 7，给每个子进程设置同等期限和私有进程组，并重定向输出。旧版对照只需对 probe 执行 run 和 build 后运行 PE。

```powershell
wang check cli.test.wang --json
wang test cli.test.wang --strict -j 1
wang test cli.test.wang --strict --native -j 1
foreach ($name in 'probe','cuts','stdlib_cli') {
    wang run "$name.wang" > "$name.vm.txt"
    wang build "$name.wang" --no-plugins -o out
    & "./out/$name.exe" > "$name.pe.txt"
    wang build-lib "$name.wang" -o "out/$name.wanglib"
    $cold = New-Item -ItemType Directory "cold-$name"
    Copy-Item "out/$name.wanglib" $cold
    Push-Location $cold
    try { wang run "$name.wanglib" > "../$name.cold.txt" } finally { Pop-Location }
}
wang build reject.wang --no-plugins -o out
foreach ($mode in 'right','left','center') {
    wang run reject.wang -- $mode
    & ./out/reject.exe $mode
}
openspec validate measure-cli-control-labels --strict
openspec validate stdlib-cli --type spec --strict
```
