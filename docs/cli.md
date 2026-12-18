# cli（内置官方包）

`cli` 是 Wang 语言内置的终端渲染包，方向参考 Bubble Tea / Lip Gloss：ANSI 颜色、真彩色、表格、进度条、Spinner、光标控制与超链接。

`import cli;` 不需要 `wang.toml` 依赖，解释器、AOT 与 Wasm 使用同一份内置源码。

需要解析命令行选项时使用独立的 [flags](./flags.md) 包；只解析参数的程序无需引入终端渲染。

## 能力

`implemented`：

- ANSI 前景 / 背景色（命名色与 `rgb_fg` / `rgb_bg` 真彩色）
- `bold`、`dim`、`italic`、`underline`、`red`..`gray`
- `strip_ansi`、`visible_len`、`pad_left`、`pad_right`、`center`、`repeat`
- `Table`：边框、按列宽对齐、ANSI 安全填充、`add_row`
- `Progress`：百分比与块状进度条
- `Spinner`：Braille 帧
- `clear_screen`、`home`、`move_to`、`hide_cursor`、`show_cursor`、`hyperlink`

`[planned]`：raw 键盘事件、alternate-screen 生命周期、鼠标事件、Bubble Tea 式 `Program` 事件循环。Wang 当前没有一等函数值，`update/view` 循环要等函数值落地。

## 可见标签和对齐

`strip_ansi(text)` 去掉本包产生的完整样式、清屏、定位、显示和隐藏光标指令，以及 `hyperlink` 的起止标记；保留链接标签与周边文本。可以互相嵌套，例如：

```wang
let label = cli.hide_cursor() + cli.hyperlink(cli.bold("图🙂"), "https://example.test/a") + cli.show_cursor();
AssertEq(cli.strip_ansi(label), "图🙂");
AssertEq(cli.visible_len(label), 2);
AssertEq(cli.strip_ansi(cli.center(label, 5)), " 图🙂  ");
```

- 长度按 Unicode 标量计数：汉字和单个表情各算一，组合附加符单独计数。不是字素数或终端的实际显示列数。表格使用相同规则。
- 支持 ESC 加 `[`，接零个或多个 ASCII 数字或分号，再接 `m`、`H`、`J` 或 `K`；也支持 ESC 加 `[?25h` 或 `[?25l`。链接标记仅识别 ESC 加 `]8;;`、地址（可为空，不含 ASCII C0 控制字符或 DEL）和 ESC 加反斜杠。
- 不完整、不认识的序列按字面保留当前 ESC，再从下一字节继续；后续完整指令仍能独立识别。**不能作为安全净化器**，不要把不可信文本或地址直接输出到终端。旧版本可能丢掉这些 ESC 或吞掉后续文字，升级后应检查依赖这种行为的日志处理代码。
- `pad_left`、`pad_right`、`center` 保留原样式，只计算一次要补的空格数。居中余下的一个空格加在右侧。宽度非正或已足够时返回原文；若预计结果（含样式）的 UTF-8 字节数超过 2147483647，构造空格前触发 `Panic`。这是可表示范围，不是可用内存保证，调用方仍要限制实际输出大小。
- 含 ESC 的输入使用 UTF-8 副本扫描；不增加模块依赖或终端操作。使用新版编译器重新构建程序和归档以获得修复。见 [Windows 局部验证](../openspec/changes/measure-cli-control-labels/verification.md)。

## 表格与单元格

用 `cli.table(headers, border)` 创建表格，再调用 `add_row(cells)`。每次添加都保存当时的单元格文本；可复用并修改输入数组。表头决定列数，少的补空，多的忽略。宽度按各列的可见标量数计算，不根据内部存储长度推断。重复 `render()` 不消费行，`clear()` 清空行并保留表头与边框设置。

复合资源键里的 U+001F 以往会被当成列界，导致后面的分数等字段被挤走。新实现保留该字符、U+001E、NUL 和相邻数字；不会去除或净化控制字符。检查这类输出时可在内存中用 `Crypto.HexEncode(table.render().AsBytes())`，避免把控制字节直接写入终端。

`rows` 的类型仍为 `List<string>`，内容是内部快照编码，不是存档或互换格式。不要手拼、持久化或跨版本恢复这些行；请使用原单元格重新 `add_row`。旧编码已经丢失的列界无法仅凭拼接串恢复。

## 进度计数

`cli.progress(total, width, label)` 从零开始。正总量下，`advance(amount)` 支持正负 int64：超过总量停在终点，撤回过多停在零点。触及任一端后仍可向相反方向移动。总量非正时保持零进度。

`percent()` 和 `render()` 直接从当前计数分别计算整数百分比和实心格数，均向下取整。即使中间乘积超出 int64，也不经过浮点数。例如完成三分之一，257 格中填充 85 格，百分比显示 33%。零宽只隐藏色块，不改变百分比；宽度决定实际构造的字符串大小，应选择合适的终端列数。

[Windows 局部验证与原始失败例](../openspec/changes/saturate-cli-progress/verification.md)

## 示例

```wang
import cli;

fn main() {
    Io.Println(cli.bold(cli.cyan("wang")));

    let table = cli.table(["name", "score"], true);
    table.add_row(["Neko", "100"]);
    table.add_row(["Mika", "98"]);
    Io.Println(table.render());

    let bar = cli.progress(10, 20, "build");
    bar.advance(3);
    Io.Println(bar.render());

    Io.Println(cli.spinner("loading").tick());
}
```

## 测试

```powershell
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\Cli.test.wang --strict -j 2
.\target\debug\wang.exe run examples\stdlib_cli.wang
```

AOT smoke：

```powershell
.\target\debug\wang.exe build examples\stdlib_cli.wang -o build\aot-lib-stdlib-cli
.\build\aot-lib-stdlib-cli\stdlib_cli.exe
```
