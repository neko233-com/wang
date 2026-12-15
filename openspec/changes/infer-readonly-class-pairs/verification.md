# W55 验收：两个只读字段的泛型类推断

Foshan，Windows x64。实测提交 `726e72a261d8f1a4e4b4f3837ca3547e721f7695`，树 `460b099f56e35bf19a9a3b2baf560fb7e470a4f2`。W55 的实现和测试来自 `635e43935fa99de35556390b03f3458f7a2130be`。复用合并候选的同一份默认 CLI 和构建目录；本轮只编译两个 Rust 测试目标，不重建 CLI。合并版包含新的 Types 对象，六个原始输入按顺序重算的 `wang_types_input_v1_42a7126b39ca6d6b6eb7f627292535c40f37910b5b8366482c01423fbd6b73cc` 与该对象和 CLI 内的标记一致。

## 实测结果

- `cargo test --locked --offline -j2 --message-format=json -p wang-core --test generic_class_pairs --test generic_classes -- --test-threads=1`：两个目标分别通过 6/6 和 4/4，均无过滤、忽略或失败。按 Cargo 本次 `compiler-artifact` 记录定位新生成的 x64 测试程序及各自的 `.d`。核对了类型参数元组顺序、按声明区分的实例复用、标量字段和 getter 类型、窄整数符号、64 实例预算及不支持的形状和动态逃逸。
- 反例 `tests/fixtures/b04-generics/wrong-getter-slot.wang.txt` 仅将检出时的 CRLF 规范为 LF，写成隔离的 `main.wang`。`wang check main.wang --json` 返回 1，只有一个错误 `E_GENERIC_CLASS_DECL`。即使 K、V 都推断为 int32，声明返回 K 的 getter 也不能读 V。诊断精确覆盖 `new Entry { key: 44, payload: 45 }`，UTF-8 字节区间 `[156,190)`，第 11 行第 17–51 列（末端不含）。未执行反例。
- 正例 `tests/b04-inferred-class-pairs.test.wang` 逐字节复制到隔离目录。`wang test b04-inferred-class-pairs.test.wang --strict -j 1` 通过 1/1，跳过 0；加 `--native` 通过 1/1，不支持 0。
- 再将正例逐字节复制为 `main.wang`，运行 `wang run main.wang`、`wang build-lib main.wang -o program.wanglib`、`wang build main.wang --no-plugins -o native`。确认 `wanglib/1`、ABI 2、唯一模块与原始输入一致，移走临时源码，在仅含归档的目录和全新 `WANG_HOME` 中运行 `wang run program.wanglib`。按 `wang.pack.json` 核对默认自链接的 `bin-aot`、COFF、x64 PE32+ 及插件关闭，并直接运行 `native/main.exe`。
- 源程序、无源冷包和 PE 均退出 0，stdout 各为 `2\n1\n41\nfalse\n43\n44\n45\n-128\n255\nwolf\n1.25\n`（11 行，41 字节），与独立期望逐字节相同。前两行是初始化器的副作用：构造式先写 key，先声明的 payload 却先求值，各一次。随后是字段和 getter 的实际值。仅冷包 stderr 有一行安装通知。
- `wang format tests/b04-inferred-class-pairs.test.wang --check` 检查 1 个文件，改动 0。离线 `openspec validate infer-readonly-class-pairs --strict` 和 `openspec validate type-system-generics --type spec --strict` 均通过。

## 证据 SHA-256

| 文件或记录 | SHA-256 |
| --- | --- |
| 正例与临时输入 | `0F6075C0100CC3592B1393912A8EA9AB05D5711B77CCA132EB3ED49E36DA54E7` |
| 反例（CRLF 检出） | `2D33FA58CE262F66B80638CDC54576BD4986517B2EB90EBADF987153C478D88F` |
| 反例（LF 实测） | `024F1153BEBDFB7E560CE6590E130585226D6BECF9313BD7E260B799FF74CB17` |
| `wang.exe` | `289AE73DADC9B13207D252268D1C56C2F101A9BC1259496882249D61778E45B5` |
| `wang.d` | `DE2FB44B9B9DA3208DC1FF8D61ACFE3C4FEF914CA7F2F07A1BCB356E019995CE` |
| `runtime-types-x64-windows.obj` | `BFC3352EE880308E0D12D68D3E7868B49A01C66F01E09CF1E659C4B316C09E2F` |
| `generic_class_pairs-d51e676f617b3dec.exe` | `57591C306D64F54ECF0DFECEDD301D9D5F2870409C77B4976D06BBF8E77E84F5` |
| `generic_class_pairs-d51e676f617b3dec.d` | `AFBD98C51BDDA318ACF806F4950CC8725B516446EDD6180C5E87D42801863E43` |
| `generic_classes-d1a2ef20a55ec0d4.exe` | `718060E2EC249FBF7FC0171DA4FE653D2035593B6BBD23BF3958B46FD5613D26` |
| `generic_classes-d1a2ef20a55ec0d4.d` | `5F5D4E2985F45D2492E3B95E5F4E1C391A1658A5EAFE3FA488EB033EA07C6D13` |
| `program.wanglib` | `DC58DE3CD0626A6C920DBDDFAA75DA47F0C79D44B9D52D0FB303050692B3E4A1` |
| `wang.pack.json` | `614490DBECAA2C84F5B8CB3B45D624ACAA9900B7AE5E79A3067D69C9E62A4A9E` |
| `native/main.exe` | `C3B16833F404998A08135B8BECB9AA521EDCA17879B6AA5A7550A7253663D400` |
| 期望及三路 stdout | `B49702B2A499DC5C8F97EB2DC4C829326A37C36066D45DFB2FD6DA708C4EC23D` |
| `w55-gate-v2.ps1` | `00E13342DCC81E5FEDB2210CD2E8CD507480976465C5F700F5B1F73C7FD4135F` |
| `raw-v2-726e72a261/raw.sha256` | `01212657B3CD0E7C5EB9C917F779CAFB8E38C4A93F64E749EB9FE1DD5BA6724B` |

本轮只运行 v2 一次。12 个 Job 均在执行前纳管，有时限、退出记录和两路 EOF，结束后 Active=0。11 个自然清空，Cargo 的一个已核归属的 `vctip` 由本 Job 收尾。未运行全量回归。结果只覆盖当前同步、只读、每个参数一个标量字段及可选直接 getter 的推断路径，不证明通用泛型已完成，也未改变公共对象布局或 ABI。
