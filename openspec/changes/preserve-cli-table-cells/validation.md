# Windows x64 窄验证计划

此页记录输入和手算预期，不是运行回执。只在新 CLI 嵌入的内置包逐字节对应下列源码后执行；不使用本地路径替换导入、不启动旧版、不在真实终端输出原始表格。

| 输入 | SHA-256 |
|---|---|
| [cli 包](../../../crates/wang-core/stdlib/cli.wang) | `B7F7B122DE85C23872E7F0A9FCC40EE9FE1009CA1F6CE2A6A59028FFC21C1AC3` |
| [手写测试](../../../crates/wang-core/stdlib/tests/cli.test.wang) | `0623FFEFB89B5CC40DB46D26588A85E3ECD9BDF936384FB31FCBD54BA9226871` |
| [健康入口](../../../tests/fixtures/cli-table-cells.wang) | `F759FF600FFB56C3B2223AF38AF6B632E8DC6DBB1B6B4672BB3A6912F5C0DD3B` |

## 独立预期

不调用 Wang 来生成预期。表头为加粗的 K 与 S，列间总有一条竖线；单元格两侧各一个空格，较短的内容向右补到指定列宽。列宽分别为 (3,4)、(6,4)、(1,1)。每格可见宽度由原始标签数标量给出，只有表头与第二张表中的青色样式不计宽。每条边框的短横数是对应列宽加二。行间一个 LF，最后一条边框后无换行。测试只输出三个表格原始 UTF-8 的小写十六进制，每项后一个 LF。不打印原始控制字节，不使用平台换行转换。

1. 同一个数组先是 `["A\u{001f}B","95"]`，再改成 `["A","B\u{001f}95"]`。两行快照必须不同，95 都在第二列。
2. 清空后第一行是带青色的 `茶\u{001e}0\u{001e}1🙂` 与 `\u{001f}\u{001e}\u{0}z`；第二行是 RS 接 US 和两个 US。两个字面码、相邻前缀与 NUL 后的 z 都应保留。
3. 再清空后为单一 x 和三个单元格（空、π、ignored）。补齐缺列，忽略多余列，不继承旧宽度。

独立对照行（十六进制编码前长度依次为 105、137、76 字节）；编码后合计 639 字节，SHA-256 `F23D5A4627007CCFCFDF6A7699CA069B635E0279EF7D8ACC9B540A931C3085AC`：

```text
2b2d2d2d2d2d2b2d2d2d2d2d2d2b0a7c201b5b316d4b1b5b306d2020207c201b5b316d531b5b306d202020207c0a2b2d2d2d2d2d2b2d2d2d2d2d2d2b0a7c20411f42207c2039352020207c0a7c20412020207c20421f3935207c0a2b2d2d2d2d2d2b2d2d2d2d2d2d2b
2b2d2d2d2d2d2d2d2d2b2d2d2d2d2d2d2b0a7c201b5b316d4b1b5b306d2020202020207c201b5b316d531b5b306d202020207c0a2b2d2d2d2d2d2d2d2d2b2d2d2d2d2d2d2b0a7c201b5b33366de88cb61e301e31f09f99821b5b306d207c201f1e007a207c0a7c201e1f20202020207c201f1f2020207c0a2b2d2d2d2d2d2d2d2d2b2d2d2d2d2d2d2b
2b2d2d2d2b2d2d2d2b0a7c201b5b316d4b1b5b306d207c201b5b316d531b5b306d207c0a2b2d2d2d2b2d2d2d2b0a7c2078207c2020207c0a7c2020207c20cf80207c0a2b2d2d2d2b2d2d2d2b
```

## 单批十项

每个进程从启动前纳入独立 Job，设上限，保存原始 stdout、stderr 和退出码，等待两个 EOF 和活动数清零。每条路径独立空工作目录和 WANG_HOME。以下命令仅列调用形状；路径取上述文件的精确副本。正式入口保留 `import cli;`。遇到首个非预期结果就停止，不追加整仓或跨平台测试。

1. `wang test cli.test.wang --strict -j 1` 和加 `--native` 分别核对 17 个通过、失败与 unsupported 为零。
2. 健康入口以 `main.wang` 运行 `wang run main.wang`、`wang build-lib main.wang -o app.wanglib`、`wang build main.wang --no-plugins -o native`。归档核对 ABI 2、入口与 cli 两模块原文、单条导入；把临时入口移出源码查找范围。仅有归档的新目录用 `wang run app.wanglib`，另直接运行 `native/wang.pack.json` 所列 Windows x64 自链接 PE。三种消费者逐字节与上面的三个整行比较；只允许冷包的正常首次安装提示。
3. 将三份 Wang 输入放在单独目录，`wang format . --check` 不写回。
4. `openspec validate preserve-cli-table-cells --strict`，`openspec validate stdlib-cli --type spec --strict`。

这里只验证内存文本和列界，不验证终端行为、持久化旧快照、超大内存边界、任意控制序列净化或其他平台。
