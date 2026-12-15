# W62：条件完整括号验证（Windows x64，2026-12-15）

实测合并候选 `55b3f964fd9e2e3f72c09c1f4f977f4b302b1250`，树 `9f203f79c6a522d6c6ef401a51a88adcef964180`。语法变更 `c2eb78ba0908112a5641075e2f425a98634138dc` 与随附源码迁移一起验证。以下均为该候选的实测，不含后续文档提交。

## 解析与迁移清单

`WANG_CONDITION_INVENTORY` 使用候选树相对路径的 UTF-8 清单。与受跟踪路径比对：669 个 `.wang`、3 个 `.wang.in`、2 个 `.wang.txt`，共 **674** 个，无遗漏、无重复。清单 SHA-256：`54F790212FEF6D14FA107FDDD7963CC437ED54C373B3250B734EEC7FE67F3D6C`。

```text
cargo test --locked --offline -j 2 -p wang-core --test condition_parentheses --message-format=json-render-diagnostics -- --nocapture --test-threads=1
cargo build --locked --offline -j 2 -p wang-cli --bin wang --message-format=json-render-diagnostics
```

- **7/7**，0 跳过、0 过滤。覆盖裸条件、只包住部分表达式、同一函数中的多个错误及其 UTF-8 字节范围、嵌套分组、注释与字符串、脚本两种入口、原守卫和布尔类型诊断、格式化后运行及源码清单。
- 清单没有发现遗留的 `E_CONDITION_PARENS`。普通文件只查解析诊断，两个脚本走脚本语法校验。另有 19 个文件出现其他解析诊断：`selfhost/cases` 的 17 个 `input.wang` 与 `case9_module/mod_helper.wang`，以及 `tests/golden-bootstrap/cases/parse-error/input.wang`。这里不声称 674 份源码全都能编译或逐一运行。
- 两次 Cargo 根进程均在启动前登记到独立 Job，退出码 0，双流 EOF；每次根退出后仍有 1 个本 Job 成员，分别在所属 Job 内清理并等至 Active=0。

## 同一 CLI 的十项定向核对

正例为 `tests/parenthesized-conditions.test.wang`。运行和打包使用字节相同的独立 `main.wang` 副本。未启用实验选项；各阶段隔离 `WANG_HOME`，未运行额外的 native 测试命令。

| 命令 | 观测 |
| --- | --- |
| `wang check main.wang --json`（独立负例） | `fn main() { if (true) && (false) {} }`，退出 1。`wang-check/1` 仅 1 个错误 `E_CONDITION_PARENS`，指向 `(true) && (false)`，字节 `[15,32)`，第 1 行第 16 至 33 列（右开）。 |
| `wang test parenthesized-conditions.test.wang --strict -j 1` | 1 通过、0 跳过、0 失败。 |
| `wang run main.wang` | 源码 VM 运行，退出 0。 |
| `wang build-lib main.wang -o program.wanglib` | 核对 `wanglib/1`、ABI 2、1 个模块，入口与归档源码一致。 |
| `wang build main.wang --no-plugins -o native` | `bin-aot`、`x86_64-pc-windows-msvc`、COFF、内置运行时、无插件，产出 PE32+。 |
| `wang run program.wanglib` | 移出原始入包副本，只把包复制到空目录，使用全新缓存，安装 1 个模块，退出 0。 |
| `main.exe` | 直接运行实际自链接 PE，退出 0。 |
| `wang format tests/parenthesized-conditions.test.wang --check` | 1 个文件，0 改写。 |
| `openspec validate require-condition-parentheses --strict` | 通过。 |
| `openspec validate language-core --type spec --strict` | 通过。 |

源码 VM、无外部源码的冷包和 PE 的原始标准输出均为 **7 字节** `1112\n7\n`（LF）。断言同时核对短路后调用次数为 7。10 个进程均在恢复执行前确认属于独立 Job，记录到各自 PID、退出码、双流 EOF、自然排空 Active=0；没有强制终止或重跑。

## SHA-256

```text
fixture         AAEF5494DFBA3A1F4FC6D5D414745F7989D1D2A13BC62B1435D51104FBE9CFD9
core-test       16B01849560F51DED65BA69297C7C2D3899E0960A7356D316E7E267B96AE7946
core-test.d     2BC5E05F383D26FB4B890C432AECBF71DA4449C0D7B84F7EB3006A1BD7534452
core.stdout     BA7EECB7192623B4DB38CAC86D62B1BA78F6C52DB603E1633E4540D75FA80701
core.stderr     84834FCD24381504A37A7EC4C4B8E812271BF4E7664B57C28BA58DDAFF4D8248
wang.exe        B0929BBDBA0BCE56B705C8422A1BACA7A9BD93B85F3DF58F19B5B606A35B4B8E
wang.d          04BC4C1C71DB8390DF1E776B919087D61FBDA84D2EFB7D035F24E80485C44E00
program.wanglib F9E6E77053C9C2A85E6844548D1A5D186F281B0434BE0475BF81BA011139B323
main.exe        190D093113E72F8662ADFF386609369245037E70C7C26A0A82CE649E01C0498E
wang.pack.json  44E75644CC5A6DABB1F8C58438B3D4AF31E669AF917B66D764192F3A6CD0C4DC
three-stdout    23D88D0241AC0ABDBB0736245F716209227B0DD7D2C572C58101B3F67C35D13A
refusal.stdout  6927E79A0D9F07B30F307207FDBAD3CB4251925B562ADF63624F86610AB89E1C
CLI raw.sha256  BB0765C95F523DA0B97AD8075CDD6DFB6BB796E4CF8529736E72176FCFDEF6D8
```

**迁移约束**：旧代码必须为 `if`、`else if`、`while` 的完整条件补括号，含旧源码的包应重新构建。此记录只验证条件分组语法及上述 Windows 路径，不代表全部语言基础或跨平台回归已完成。
