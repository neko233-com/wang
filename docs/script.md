# Wang Script：直接执行语句与管道

`wang script` 使用 Wang 自己的类型检查器和解释器。无需创建项目，不要求写 `fn main()`。命令示例使用 PowerShell 7，外层单引号可避免宿主提前展开代码。

## 快速上手

```powershell
wang script -e '6 * 7'
wang script -e 'let who = args[0]; "Hello, {who}!"' -- 王
wang script -e 'import datetime; datetime.is_leap_year(2028)'
'let n = 21', 'n * 2' | wang script -
'  pear ', ' apple ' | wang script --each -e '"{lineNo}: {line.Trim()}"'
```

依次输出 `42`、`Hello, 王!`、`true`、`42` 和带行号的两行。把输入作为参数或管道数据传入，**不要把外部文本拼进源码**。

创建 UTF-8 文件 `report.script.wang`：

```wang
#!/usr/bin/env -S wang script
import fs

if (args.Len() != 1) {
    Io.Eprintln("expected a path")
    return 2
}
let path = args[0]
let body = fs.read_text(path)
Io.Println("{path}: {body.Len()}")
```

```powershell
wang script --check report.script.wang
wang script report.script.wang -- README.md
wang format report.script.wang --check
```

首行 `#!` 和可选 UTF-8 BOM 均被识别；Wang 本身不执行 shebang 中的命令。文件相对导入以脚本所在目录为基准，读写数据文件仍按程序的工作目录和文件系统约束执行。

## AI 工具：把指令与输入分开

工具可以直接启动 Wang 可执行文件，不需要先起一个 shell。参数数组示例（由调用方的进程 API 传递，**不使用 shell 拼接**）：

```json
["script", "--input", "--error-format", "json", "-e", "Json.Order.Get(Json.Order.Parse(input), args[0])", "--", "user.id"]
```

向子进程 stdin 写入 UTF-8 数据 `{"user.id":42}` 并关闭写端，stdout 得到 `42`。用退出码判定成功，检查错误时读取 stderr。源码必须可信；来自用户的路径、文本、JSON 放在参数或 stdin，不拼进 `-e`。预检时加 `--check`，不读数据也不运行代码。

```powershell
'{"user.id":42}' | wang script --input -e 'Json.Order.Get(Json.Order.Parse(input), args[0])' -- user.id
' OK a ', ' ERR b ' | wang script --each -e 'let t = line.Trim(); if (t.StartsWith("ERR ")) { Io.Println(t) }'
```

`--input` 把整段数据读入内存，保留空串、引号和实际收到的换行。调用端 shell 可能自行补换行。处理大文件或持续到来的日志请用 `--each`，不要为每行启动一个进程。**裸 `wang script -` 是执行源码**，不要传入未信任数据。见[实测与原始样本](script-benchmark/README.md)。

## 命令约定

| 形式 | 行为 |
|---|---|
| `-e CODE`、`--eval CODE`、`-c CODE` | 直接执行源代码，不写临时源码 |
| `PATH`、`-f PATH`、`--file PATH` | 读取脚本；位置参数只当文件名，不把找不到的路径猜成代码 |
| `-` 或省略来源并重定向 stdin | 读到 EOF 后编译一次。交互终端无参数提示用法，不是 REPL |
| `-- arg1 arg2` | 隐式入口提供 `args: [string]`；也能用 `Os.Args()`。首个参数不是脚本名 |
| `--input` | 内联或文件脚本通过 `input: string` 接收 UTF-8 stdin 全文；不能与 --each、stdin 源码或显式 main 并用 |
| `--each` | 文件或内联代码编译一次，按顺序处理 stdin；不可与 stdin 源码、显式 main 混用 |
| `--check` | 加载依赖并检查，不加载 VM，不执行顶层语句或全局初始化；依赖解析仍可能访问网络与缓存 |
| `--profile NAME` | 选择最近的 `wang.toml` 模块策略。未知配置或无效清单报错 |
| `--error-format json` | 编译与运行诊断写 stderr，每行一个 JSON，含源文件、行列和 notes。用法错误由 CLI 处理 |

## 语义和边界

- 顶层普通 `let`、`var` 是隐式入口的局部变量。可定义普通函数和类型；辅助函数不能捕获入口局部变量，显式传参。导入模块、函数体和类型声明仍用正常语法。
- 自由语句与 import 在完整表达式后的换行、右花括号或文件末尾可省略分号。同一行需分号分隔；可继续解析的多行表达式不会被按行切断。显式 `return` 后换行即空返回。
- 无脚本级 `return` 时，最后一个未写分号的表达式自动输出非 void 的值。写分号则不回显；`Io.Println` 不重复输出。存在脚本级 return 时改用退出码模式：显式输出用 `Io.Println`，`return 7` 传递 7，空返回及正常结束返回 0。脚本错误为 1。
- `--each` 提供 `line: string`（除换行外保留原文）和 `lineNo: int`（从 1 开始）。每行局部变量重新创建，已加载模块和全局状态共享；空行保留，末尾无换行也处理。空输入不执行行体。非零返回或错误立即停止，运行错误附带输入记录编号。不要在此模式再用 `Io.ReadLine()` 消费相同的输入流。
- 文件中已有 `fn main()` 或 `fn main(args: [string])` 时按常规模块处理，不能混合自由语句。普通 `wang run` / `check` / AOT 不改变。检查脚本用 `wang script --check`；目录格式化仅对 `*.script.wang` 选择脚本语法，普通 `.wang` 仍按正式模块校验。
- 沿用解释器、依赖、模块和宿主权限，不等于权限沙箱。只执行可信脚本。没有 PowerShell 命令别名、自动 shell 执行或跨进程共享会话。

## 仓库内可直接使用的工具

```powershell
wang script scripts/wang-source-report.script.wang -- crates/wang-core/stdlib
'{"user.id":42}', '{"user.id":77}' | wang script --each scripts/json-field.script.wang -- user.id
```

[源码分类](../scripts/wang-source-report.script.wang)统计目录中的模块、脚本和测试路径，不代表 GitHub 使用量。[JSON 字段提取](../scripts/json-field.script.wang)按字面键提取 JSON Lines 中的值，空行跳过，缺字段报告记录号并返回 1。

运行 [CLI 集成测试](../crates/wang-cli/tests/script.rs)：`cargo test -p wang-cli --test script --locked`。10,000 行流式校验是**一条**稳定性用例，不计作 10,000 个独立测试。
