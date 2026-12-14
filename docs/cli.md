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
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\cli.wang -j 4
.\target\debug\wang.exe run examples\stdlib_cli.wang
```

AOT smoke：

```powershell
.\target\debug\wang.exe build-cpp examples\stdlib_cli.wang -o build\aot-lib-stdlib-cli
.\build\aot-lib-stdlib-cli\stdlib_cli.exe
```
