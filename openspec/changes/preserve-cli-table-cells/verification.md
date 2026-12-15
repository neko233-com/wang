# 表格列界：Windows x64 局部回执

2026-12-15，Foshan。受测头 `2286c3e5b99d23729cef6bbae24350b591fbca24`，树 `28228f433235e935979380610d6f24cbc5af44d3`。本变更的 11 份文件与 `dc9e9d636f76223e57b7ba49ab5eb76c8adb8585` 完全相同。与整数恢复组合后仅编译一次共享 CLI。原始 [输入、独立期望与命令](validation.md) 未改动。

## 观察结果

- `cargo build --locked --offline -j2 -p wang-cli --bin wang --message-format=json-render-diagnostics`，默认功能、开发配置 debug=0。确认真实 Cargo 产物、整体依赖文件及 core/AOT/CLI 三份局部依赖文件；编译器内含四个已核实 Windows 对象和本次 13,766 字节的 cli.wang（偏移 27,649,990）。无第二次构建。
- 单文件用例：解释器 17/17，未跳过；严格原生 17/17，0 unsupported。原有 14 项仍通过，新增三项覆盖复用数组、不误解码字面 RS0/RS1、列宽、空列与清空。
- 消费者以原 `import cli;` 运行。源 VM、独档 ABI 2、直接执行 AMD64 PE 各返回 3 个小写十六进制行，每路 639 字节，逐字节等于独立期望。三张原始表格依次为 105、137、76 字节。两行不再碰撞，样式、U+001E、U+001F、嵌入 NUL、其后的 z 和第二列 95 均按输入保留。没有向终端写入这些控制字节。
- 冷目录只有归档，临时源移出 .wang 路径；归档内 main.wang 仅链接到 deps/pkg0/cli.wang，两份模块源码逐字节吻合。冷启动 stderr 仅有正常首次安装提示，其他两路 stderr 为空。默认原生构建使用 `--no-plugins`，核对 bin-aot 清单、pe_runtime 和 PE32+ AMD64 文件头，再直接执行 main.exe。
- 3 个文件 `format --check`，0 改写；`preserve-cli-table-cells` 与 `stdlib-cli` 两项严格验证均有效。构建 Job 及 10 个消费者/规范 Job 启动前即入组，退出 0、两路 EOF、活动进程均自然归零，无强制结束。消费者各有独立空 WANG_HOME；未执行历史程序或额外回归。
- 本组只证明原单元格内容、按标量计宽及公开方法的快照行为。不承诺旧版内部行的可恢复性、控制字符安全净化、真实终端字宽、超大内存边界或其他系统。

## SHA-256

| 文件或证据 | 摘要 |
|---|---|
| CLI | `F68D106157AD1F9B129D64E8030E584C35655D15C83313F0B6BD6B888424FF8D` |
| wang.d | `51CFDC1D47ECC6312A5B1C47E719592376B375E70DCFBD9165757FC7699CEDE1` |
| 五件构建产物索引 | `6916E38E6643F2199ACBCD480873F9A0F284DA87E7754F27D831F16589B91552` |
| 构建回执 | `78840F3335F4483DA0910725664322499B2AC4E17C9AEB7FCC46F9DE0F7B4B53` |
| 构建 Job | `90F2241C43A40AAA6E8CE6509E408CDCA4D87173E5FE19210A9B61C34FB16DE7` |
| 三路标准输出与独立预期 | `F23D5A4627007CCFCFDF6A7699CA069B635E0279EF7D8ACC9B540A931C3085AC` |
| ABI 2 归档（15,540 字节） | `0A0293BF3B9D378434B20D5368EB9B4F5D8E146A80B036DA845ACB1D72945FC5` |
| main.exe（25,600 字节） | `F7735F337E399DF705B64F2BD0B7463DF9399CBE8EA597212889895BEEA14DF5` |
| wang.pack.json | `415F8087DABE692D71C62FFA281451CCBCEED24AC40A219E4879C33BA12CCB7B` |
| 构建脚本 | `C90E06981171A9C912E8ADC662F512F9B04D0C98CAF3F67207F459E53A9A1D5D` |
| 消费者脚本 | `F9224CD836D1E97EB626FAF6FC3E65CCCCA2BF3BBA31C1066AD008761A93087D` |
| 消费者回执索引（81 项） | `26D2D1D4A100F52A2309FDD74496B6C827534801F1F4ADE7694FB949468EBBE0` |
