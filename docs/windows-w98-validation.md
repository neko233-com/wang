# W98 Windows 局部验收

Foshan / Windows x64 MSVC。基础 `e2f5b3c9f05d77f0ed01066eff6f99ce1df82f32`；产品 CLI 实际受检源码 `f89f7faef65a2c89a3a08b3fcd6606c3649fba89`，最终测试候选 `583e6f47371c89965f0619d3ae6a079ac2c4cbcd`，树 `8dc71120d9e61eef0670330dcbaefc3faa24b54f`。

默认 Windows x64 普通 worker 将逻辑终态与原始线程句柄的实际退役分开；退出门槛包含必需的物理回收，等待和关闭移出任务图锁。`Task.Join()` 保留逻辑终态与多观察者语义，不扩大到可挂起任务或宿主。

Windows `fs.lock_exclusive` 通过原有文件 API 打开独占写入的普通文件，不清空原内容；同一文件正被其他经同一协议的拥有者持有时立即报告冲突。关闭锁不删除文件，无许可时不创建。普通文件 API 和非 Windows 路径不变。当前只验受控本地目录和常规路径，不承诺防并发目录替换或网络卷行为。

## 实际结果

- **默认原生普通 worker。** 默认无插件 Win64 链接与独立空目录 PE 两步实际均返回 0、双流结束且自然归零。PE `327450A49E43A02B1448F554FDA4DE62C3D8BCF660A395BA1C3E635230AA5A36` 输出精确 24 字节 `handled\njoined\ndetached\n`，stderr 为空，实际 IAT 26 项仅来自 kernel32 并含已测四个线程 API。原生应用收据 `95CCC9D90C764ECAD2F84D56914996CA9057C323833AEBF2FAF43F0ED0446B32`。此点只表明用户可见终态、重复 Join 与保留的 Arc，不单独证明物理句柄退休。
- **独立 C 夹具。** 独立原生夹具测得的 AMD64 PE `FA68F9F7E1DC82E7B8886626850363295CC029C6B84DDEC8EB5072FCBAF417BC` 的入口实际直调夹具的 `main`，有 48 个真实 kernel32 导入。命名的隔离链接测试只链接已封存的两个 COFF，未启动应用，自然归零；收据 `FE2AD2EC364C6D15464EEC24D15D914516B059DBF29B1AD11A791ABBB687735D`。 独立私有 PE 实测 `200/a→201/b+EOF→202` 握手。确证普通任务可以先形成逻辑终态，仍存活的原始 OS 线程稍后被回收；夹具核对两个真实线程信号与关闭、一次脱离任务释放。真实进程 158 毫秒退出 0、stdout 为 12 字节、stderr 空、所属 Job 双流结束并自然归零；收据 `1BB173D6151D69446D69C786A521936B98CE38570E4A39831B5A997E0F244A4E`。没有故意制造系统调用失败，也不代表可挂起任务。
- **原生和 VM 文件锁。** 同一 CLI 的源码 VM、无松散源码 ABI2 与空运行目录的独立 Win64 PE，分别在外层独立握住文件时得到 5 字节 `busy\n`，释放后得到 11 字节 `reacquired\n`。每条路径都核对原文件的身份、内容和写入时间不变；新文件为空，无权限的文件保持不存在。真实 ABI2 `758DBD2BF06C02D8E895415B05BAF05242AFB75B6A648370F530BF316F4239B0` 只有两个模块和一个源码包边；真实原生 `426BE2D4F83CB3BD1E3D095648390F7EEF6FC348ED45114E8B77BC5749A42404` 的实测导入表包含 kernel32 的 `CreateFileA`、`GetFileType`、`GetFileInformationByHandleEx` 和 `CloseHandle`。打包、原生链接和六个程序共八个 Job 双流 EOF、自然归零，封存收据 `E04495C0DCA113AC8D9134BA5DA425E93D1EB1C107D0ED8ED9BD093F38863A1E`。
- **静态路径检查。** Core 仅运行一项 Windows 常规路径、设备名、替代流等词法分类用例，不做 I/O。实际退出 0、空 stderr、自然归零；收据 `D9B83DD595AC22E43052B8C38AB1876C2B5F12A39B14A6B20B45C06DEE027119`。
- **严格规范。** 锁定同一文件的项目规范仅运行单项严格验证 `reserve-win64-file-lock`，实际返回 0、双流结束且自然归零（`74847D29C2D564844CEAB39731A3BA58F65930DAF98ADC5237DC4843D62A3683`）。先前命名分支前置校验拒绝不计作实际验证。

## 构建和首轮记录

两个真实首轮 C 编译都在原有 MSVC C 设置下拒绝 `_Static_assert`；未生成可用对象。只把布局断言换成同义的负数组类型检查，保留原编译参数，重新测量两个原生对象。首次 CLI 根编译成功，两个 EOF 已确认；唯一已知所属辅助进程另行回收。之后完全缓存的独立确认自然退出。最后单行改动只在 `cfg(test)` 私有选择器，实际四份生产依赖不含该文件，原 CLI、原生对象和证据保持不变。 生成 FS `63868E13C62A571BF11C81E496B0F8C943C56D4D5EB7F41CF9536CD896ACA659`（`479A5A6E773AA3B5D87D32720B6E685AB605E1D2CE755B94996A8C68EFB516C3`）和 Types `A57D421D4FB7D454C45156A0921EC601724A7B88A2F451BDD4C438F5B25927C7`（`AAD627C2776DFDDB51F3C83BB74D35C4F98DE31D39BA3DC30C7EFF85448BEB57`）；Sync/Log 未变。实际 CLI `6285D3327125E3F4994C668F8D88D72D1657431209AA10403FF8A302900179CE`，缓存确认 `3115EE167CD670BA0DBD6656E5C6D3290AF40E4ECA7672CCF12EFA4DA2F2B98E`。

文件锁外层首轮只在实际 Job 前拒绝了 rustc 正常的 `src/../stdlib/fs.wang` 路径拼法，核对规范化路径和绝对依赖条目后才启动八个原定作业。Rust 测试合并编译实际成功并封存 Core/AOT 两个程序，继承的旧选择器计数前置校验阻止了测试启动；后续使用同一实物分别只启动预定一项 Core 和命名的链接选择器，不重复编译。

只使用 Foshan 本机定向检查，未用 GitHub Actions。没有做 Windows 整仓回归、正式 72 小时长稳、真实 MSI 安装与回滚或跨平台验收；完整基础契约仍为 7/25。
