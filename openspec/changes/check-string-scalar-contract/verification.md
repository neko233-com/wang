# Windows x64 字符串核心语料验收

2026-12-15，Windows x64 MSVC。实测提交 `eb30245280f2a630f2afc1423bf315d1ed6e7ca5`（树 `e8fad94f0737389a164ace80bc163a742a2ddbbb`，父 `c02866e3e212da87f5dc393d9587928547c6fdc2`）。本记录和状态栏更正晚于实测，未改变语料、运行时或规范正文。摘要均为 SHA-256，代表该次实物，不承诺不同构建逐字节相同。

## 通过项

按 [design.md](design.md#reproduction) 执行一次指定的离线 Cargo 组，使用独立目标目录、独立 TEMP/TMP、默认运行时和两路编译并发。`utf8_byte_offsets` 的唯一测试 `byte_and_view_decoding_report_the_same_utf8_sequence_start_in_vm_and_default_pe` 通过，0 失败、0 忽略、0 过滤，测试用时 2.96 秒。另对本变更和 `language-core` 各做一次非交互严格检查，均通过。

- 检查器：对可重绑定的 `string` 分别读取和写入 `s[0]`，均退出 1；断言诊断及 UTF-8 半开字节位置。
- 正常输入：源码 VM、移除外部源码后仅含归档的冷目录 VM、自链接默认 AMD64 PE 都退出 0，标准输出各 298 字节，逐字节等于独立预期（含 NUL），应用标准错误为空。冷归档另核 ABI 2、唯一模块与原语料一致，区分归档提示与应用输出；PE 核对 `bin-aot` 保留信息、头和机器类型。
- `e\u{301}\0👩\u{200d}💻x` 为 7 个标量、16 字节；U+200D 独占一个标量。核对组合形式不归一化、比较跨过 NUL、补充平面顺序不同于 UTF-16 码元顺序。视图和父缓冲互见写入，但已发布的字符串、另一次转换及复制切片不变。
- 每路另有 18 次严格解码拒绝（8 种输入各测缓冲和非零起点视图，另测两个截断窗口）及 5 次越界拒绝。每次均退出 1、标准输出为空，诊断匹配期望，坏序列起点相对当前窗口；不要求 VM 和 PE 的越界文案相同。

| 实物 | 摘要 |
|---|---|
| Wang 语料 `support/utf8_string_units.wang` | `D7744DEEAAE708F765B4ABC1B63CC3B92F9CA636125AE75C186F13777A7F3818` |
| Rust 驱动 `utf8_byte_offsets.rs` | `CDC031840E35095A25B03C92FD9384583942E3C3F43E87C50951573E6170B488` |
| CLI `wang.exe` | `78D0F8ABCA2FB5D1B7295D0E1EABBDD322BAE2A600A1FC982C219BA497687AEA` |
| 集成测试镜像 | `6D01AB4C516DFC5E8A99B916B84662E5E424B90FFF3AA4AD428BF314F28F318C` |
| `text.wanglib` | `55ED735CE67D71B4C4D609453672D901124F77D1201C8AB8FF9469B78F7BEE96` |
| `native/main.exe` | `16DECEF9FCF7E70711BE77BD270960A42997E70CA6DD8EA53645B2A2ED6CD797` |
| 三路正常输出各自摘要 | `BE518481F59DC6C2646FFC6265F04677E49B703DA71236A7B3F3D18BA8F6F0DF` |

复用校验过的 Types、FS、Sync、Log 对象，没有重新生成 COFF。CLI 内唯一 Types 来源标记为 `wang_types_input_v1_42a7126b39ca6d6b6eb7f627292535c40f37910b5b8366482c01423fbd6b73cc`。

外层 Cargo 进程 120252 在执行前纳入专属 Job，限时 720 秒，约 116.47 秒收尾，退出码 0、双流 EOF。退出时 Job 内仍有经归属核实的编译辅助进程 `vctip`（90784），只清理了该 Job，活动成员 1 → 0，不是全部自然退出。两个严格检查的独立 Job（117496、119196）限时各 30 秒，均退出 0、双流 EOF、活动成员归零。驱动内部 76 次命令（2 次检查、2 次构建、三路各 24 次运行）每次独立 Job，限时 20 秒，均断言无捕获或回收错误；未单独导出每个内层 PID。

## 仍阻塞：Windows 文件系统返回的文本

这组证明的是上述输入，不是所有 `string` 生产者的 UTF-8 保证。在实测版本中静态核对到以下活动路径，未额外操作本机文件系统进行复现：

- `crates/wang-core/stdlib/fs.wang:46–60` 和 `crates/wang-aot/src/lib.rs:181–184,4542` 将 `fs.normalize/join/root` 接到 `wang_win_fs`。在 `crates/wang-aot/src/runtime_types.c:3901–3913,3985–3999,5256–5285`，默认根来自 `GetCurrentDirectoryA`。当系统窄字符编码不是 UTF-8 时，根目录及使用它的路径可能含非 UTF-8 字节。`t_sys_str`、`t_wstr_new` 复制原始字节（3917–3919、892–909），JSON 的字符串投影直接返回原值（1759–1762）。
- 同文件的目录枚举（4372–4404、5467–5476）使用 `FindFirstFileA/FindNextFileA`，临时路径（5596–5604、5666）也继承根字节。这些出口与 `os.cwd` 的宽字符转换（5777–5802）不同。VM 路径帮助器使用 Rust 字符串（`crates/wang-core/src/builtins.rs:4911–4928`）。
- 仍需保证所有成功发布的路径文本是合法 UTF-8，保留原授权与实际操作的路径身份，不能靠修改显示文本来推断文件操作正确。文件系统链待独立修复和验收。未证明完整 P0、字素分段、归一化、任意宿主或其他平台。
