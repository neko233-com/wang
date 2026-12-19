# Wang 历史证据账本

**只供追溯，不是执行清单。** 当前分数、待办和门禁只看 [PLAN.md](PLAN.md)。文中的“当前”“下一台电脑”“停止”、旧命令和产品范围只反映当时的记录，不是给今天的执行指令。旧勾选按原平台、版本和证据解释；未勾只代表当时未签收，不与现行清单相加。

[初始估分](#进度基线) · [S01–S103](#切片记录) · [换机记录](#换机交接) · [按批次查证](#foshan-批次) · [旧版远景](#旧版远景)

截至 W46，原文取自 [主线记录 6c78a4e](https://github.com/neko233-com/wang/commit/6c78a4e12823562426ce6efc089682c88e9f8c91)。下列节号和交叉引用沿用[当时的完整计划](https://github.com/neko233-com/wang/blob/6c78a4e12823562426ce6efc089682c88e9f8c91/PLAN.md)。现行合同、工作项和验收条件继续在根计划维护；本账本保留原始估分、测试边界、失败记录和当时的勾选顺序。

## 近期公开主线：Windows 局部验收

| 主线提交 / Git 树 | 已核对的范围 |
|---|---|
| [`bd20b96b`](https://github.com/neko233-com/wang/commit/bd20b96bc5a4c2eb81a6c4bbcce4ab1b0533812e) / `19f245ab88a95850367ea0e86269020b597015c7` | Windows x64 本机跨修复轮次累计 116 个不同的定向用例通过，并保留修复前的失败记录；两个行为样本各在 VM 与真实独立 Win64 PE 对拍。Windows 长路径 Git 缓存的完整定向组通过。不是在最终提交上重跑全部 116 项。 |
| [`cb8b113f`](https://github.com/neko233-com/wang/commit/cb8b113f48c7f7e740f6b86c7413bce496451ffc) / `dbd5389098c9bbdd39e4643a9a640fedc4a6de61` | 该精确树的 18 项受影响范围检查通过：1 项真实 stock 执行、7 项 Core、6 项解析器、4 项 AOT。核对了测试进程退出与临时产物清理。 |
| [`28cef9bc`](https://github.com/neko233-com/wang/commit/28cef9bc8c1ab5387696ededa9d79bbec8107618) / `3215f9c9196a51f54b8cdc2ee4d84e000c6ad6e9` | 本机 Win64 独立重建宏关闭（OFF）的 FS 对象，合并后的 191,964 字节与版本库 stock 对象逐字节相同（SHA-256 `D5FD83F6D16115CF9E89855F6D8BBEF1FC731A76BC0C47DC0169B4C82F67B1FB`）。编译器退出 0、双 EOF 后，仅回收一个已核准的同作业 `vctip.exe` 辅助进程，编译作业不记为自然退役；合并自然退出 0、双 EOF，最终均无残留进程，本轮对象及临时目录已清理。 |
| [`ebe09a18`](https://github.com/neko233-com/wang/commit/ebe09a18d4d1db62125c618ec398f99ce80f86f7) / `fbdc524ff9b27fae57973f884afdf5095dad910d` | 五项 Windows 定向用例通过：stock C02 选中分支、D08 可移植块证明，以及普通 ABI 2 在途请求跨不兼容候选拒绝、兼容版本保状态提交与旧代退出。不是通用任务控制流或原生插件卸载验收。 |
| [`fe77114`](https://github.com/neko233-com/wang/commit/fe77114f1ca474145719a4f47cbe74b260b23df1) / `f1d9b1176cf18692eb6505c98f71f26be6475c56` | 十项 Windows 定向用例通过，覆盖显式类 `Option` 存储、非法字符精确 UTF-8 区间与恢复后的磁盘导入阻断、有界的持久块索引。普通独立 Win64 PE 实跑输出 `class-option:42`，所用生产源码与 `46c1bea2` 相同；该后续提交只修订测试。8 TiB 仅为内存中的虚拟偏移，不是磁盘体量或吞吐实测。 |
| [`37a47612`](https://github.com/neko233-com/wang/commit/37a47612c0e6db3654205387c363295b9c9cc078) / `3e3d85e33546e6a47b33479759e34f7d0e066344` | 十二项 Windows 定向用例通过。验证普通双槽 FIFO 取消后同组另一任务仍可等待；Win64 受检 DLL 的 0/1 参数 `float32`／`float64` 在源码 VM、ABI 2、独立 PE 均输出 `win64 scalar float ffi: ok`。六次小样本真实资源 CLI 进程覆盖打包、索引登记与复用、读取与拒绝，以 65,539 字节分片验证边界。 |

各批覆盖可能重叠，不合计去重总数，也不推定后续候选通过。普通 D07 C 宿主的独立小样本实证见[夹具运行记录](crates/wang-embed/tests/fixtures/ordinary_app_rollback.md#observed-windows-x64-receipt-2026-12-17)，不算受保护发行。本节不是 Windows 整仓、MSI 实装、长稳或跨平台签收；没有启用私有 typed-frame `ROLE`，没有运行 GitHub Actions。按 [PLAN.md](PLAN.md)，总进度估算仍为 **79.30%**，完整基础契约仍为 **7/25**。

上述 OFF 对拍只核对默认对象字节，没有构建 ON、启用 `ROLE`、改动跟踪资产或运行生成的程序。该次作业没有记录实际载入模块的完整清单；从启动前到退出、能核对遗漏的受控映像载入观测仍须另行验证。OFF 结果不替代完整生产收据。

## 进度基线

> 历史起点，不是现行进度。

## 0. 总进度与验收口径

自 2026-12-14 起，每次稳定推送报告**当前交付范围的总进度估算**、Windows 核心和其他四平台本轮验收状态。百分比按下列能力域加权：估算可按新证据修正，不是测试通过率、代码体积或小项数量。只把已完成并有对应证据的交付计入进度，不把子集测试当作完整契约关闭；编译器自举、游戏主机实现和不在范围内的产品发行不计入分母。

| 交付域 | 权重 | 2026-12-14 基线估算（已推送 7aa3257） |
|---|---:|---:|
| Windows 语言语义、检查与可执行 IR | 22% | 70% |
| Windows 运行时、内存、任务、热换与原生／宿主 | 23% | 60% |
| Wang 写的标准库、官方二方库、工具及消费样例 | 25% | 45% |
| Windows 可复现门禁、性能、长稳及交付文档 | 10% | 60% |
| Windows 完成后，macOS、Linux、iOS、Android 的真实验收 | 20% | 0% |

这份基线为**总进度约 46%，Windows 核心约 65%**；严格基础契约仅 1/25 整项关闭。Windows 核心按前两行权重折算。当前基线未完成通用异步、内存／生命周期、热更回收，也没有把库与工具迁移或其他平台验收算作完成；后续估算保留这些未验边界。

## 切片记录

> 以下是原 §3 的精确范围，包括旧设备的整仓、产品与宿主证据。不能据此勾选当前 Windows 门禁。

## 3. 已完成并可打勾的切片

| 证据 | 精确范围 |
|---|---|
| [Windows 稳定主线 20d7bce](https://github.com/neko233-com/wang/commit/20d7bcefb5bc4f1cb284f7a61fd4205fe540ef07) | NEKO233 x64：VM 和原生逐项匹配，各 56,337；4 个预期 VM 跳过、原生 0 unsupported、0 失败，217 项严格规格。日常只一轮，不算发布。 |
| [Win64 双渲染 009331d](https://github.com/neko233-com/wang/commit/009331d55988597bc55666906a50ad61f1dfa8db) | 真 Demo3D 场景、材质、键盘和玩法在独立嵌入宿主通过 WGL 与 D3D12；隐藏窗口实际 GPU 回读，重置逐字节一致。不是正式播放器换装。 |
| [Win64 完整性补充 59b3e86](https://github.com/neko233-com/wang/commit/59b3e863ea3f87ce1e6c6ca418fea64abba402c1) | NEKO233 x64：同一批 VM / 原生各 56,339，4 个预期 VM 跳过、0 失败/unsupported、221 项严格规格；并实测新增 Canvas 粒子与跨进程 Demo3D 存档。 |
| [Windows 稳定批次 cb265ea](https://github.com/neko233-com/wang/commit/cb265ea876f8991ae8e83d3ca896b9a5d8d9c176) | NEKO233 x64：VM / 原生各 56,344，4 个预期 VM 跳过、0 失败/unsupported、226 项严格规格；实际 Demo2D D3D12 精灵通过硬件回读。 |
| [Windows 稳定批次 217b65e](https://github.com/neko233-com/wang/commit/217b65e68bbcb2305a3a5e9695986d0c1d8c59fd) | NEKO233 x64：VM / 默认 PE 分别 56,352，四个预期 VM 跳过、0 失败／不支持，240 项严格规格；本机 C 和 .NET 验证均通过。 |
| [Windows 稳定批次 c1c0381](https://github.com/neko233-com/wang/commit/c1c038198d3f1b597da0c24f0b62d39e359e5d48) | NEKO233 x64：VM／默认 PE 按用例身份各 56,370，通过同一批次 .NET 和 C 验证；四个预期 VM 跳过、0 失败／不支持，267 项严格规格。不是整个 Windows 语言验收。 |
| [Windows 稳定批次 0fe210b](https://github.com/neko233-com/wang/commit/0fe210b174c95c4f2b4fdd22a066533a00cc4c80) | NEKO233 x64：VM／默认 PE 按身份各 56,372，四个预期 VM 跳过，0 失败／不支持；真实 C、.NET 与单独的私有 IOCP 验证通过。 |
| [Windows 稳定批次 5a224a7](https://github.com/neko233-com/wang/commit/5a224a749a76b1f9c25df0534d24528abbcb7b8e) | NEKO233 x64：VM／默认 PE 按身份各 56,373，四个预期 VM 跳过，0 失败／不支持；真实 C、.NET 与独立私有 IOCP 双确认均通过。 |
| [Windows 稳定批次 2e85dc0](https://github.com/neko233-com/wang/commit/2e85dc0d165d1f91dc65a73cdc94c183b2e76c5d) | NEKO233 x64：VM／默认 PE 按身份各 56,378，四个预期跳过、0 失败／不支持；一轮本机门禁，真实 C 和 .NET 均通过。 |
| [Windows 稳定批次 9b16440](https://github.com/neko233-com/wang/commit/9b164404e42592a074839acb6100d0afc8c7aaac) | NEKO233 x64：VM／默认 PE 按身份各 56,378，四个预期跳过、0 失败／不支持，真实 C／.NET 与新增实际计时器、监听专项通过。 |
| [Windows 稳定批次 df56498](https://github.com/neko233-com/wang/commit/df5649893271042602d0772c7598a1ff28f54102) | NEKO233 x64：VM／默认 PE 按身份各 56,379，四个预期跳过、0 失败／不支持，真实 C／.NET；新增同模块叶函数直调专项。 |
| [Windows 稳定批次 010f0ff](https://github.com/neko233-com/wang/commit/010f0ff739ceb1599ed28f7f5f60942d6bc636bd) | NEKO233 x64：VM／默认 PE 按身份各 56,381，四个预期跳过、0 失败／不支持，真实 C／.NET、独立 Task 基线均通过。 |
| [Windows 稳定批次 f93dbab](https://github.com/neko233-com/wang/commit/f93dbab653fd861be216afbab3cc8e7bf0b93e2c) | NEKO233 x64：VM／默认 PE 按身份各 56,381，四个预期跳过、0 失败／不支持，真实 C／.NET、万帧回放与私有 Task 父边专项通过。 |
| [Windows 稳定批次 02840b3](https://github.com/neko233-com/wang/commit/02840b34c58cd275ef016c21bbcb797781e0f237) | NEKO233 x64：VM／默认 PE 按身份各 56,381，四个预期跳过、0 失败／不支持，真实 C／.NET、单项目 JSONL 和原生按值 SIMD 专项通过。 |
| [Windows 稳定批次 6f89020](https://github.com/neko233-com/wang/commit/6f89020c59999afab8f3120536949e1cdd2e3074) | NEKO233 x64：VM／默认 PE 按身份各 56,381，四个预期跳过、0 失败／不支持，真实 C／.NET 与离线路径锁专项通过。 |
| [Windows 稳定批次 d0ec00f](https://github.com/neko233-com/wang/commit/d0ec00f1a7c83767cdc24d82a7acac07b03cdf5b) | NEKO233 x64：VM／默认 PE 按身份各 56,382，四个预期跳过、0 失败／不支持，真实 C／.NET 与只读局部紧密值数组专项通过。 |
| [Windows 稳定批次 1133eba](https://github.com/neko233-com/wang/commit/1133ebae50ce85e7c3c297d0a1bb2dcd845dfe3b) | NEKO233 x64：VM／默认 PE 按身份各 56,383，四个预期跳过、0 失败／不支持，真实 C／.NET、紧密值数组行替换与 Task 参数通过。 |
| [Windows 稳定批次 a811c02](https://github.com/neko233-com/wang/commit/a811c02e970ccd1f6c52a0413fa7d60b023605e4) | NEKO233 x64：VM／默认 PE 按身份各 56,383，四个预期跳过、0 失败／不支持，真实 C／.NET 与嵌套导入源码诊断通过。 |
| [Windows 稳定批次 e028ccb](https://github.com/neko233-com/wang/commit/e028ccb3d2d1f26523453f0c3330c6cc037c5d62) | NEKO233 x64：VM／默认 PE 按身份各 56,386，四个预期跳过、0 失败／不支持；真实 C／.NET 与泛型比较、Round 专项通过。 |
| [Windows 稳定批次 b365033](https://github.com/neko233-com/wang/commit/b365033eb43a5727ca3cc0ac626a87142ec98741) | NEKO233 x64：VM／默认 PE 按身份各 56,386，四个预期跳过、0 失败／不支持；真实 C／.NET、CLI 内容监听与受检普通 Task 叶函数通过。 |
| [Windows 稳定批次 8f11910](https://github.com/neko233-com/wang/commit/8f119104ef26032cbba7e4c6d761a2ef011b3b8a) | NEKO233 x64：VM／默认 PE 按身份各 56,387，四个预期跳过、0 失败／不支持，真实 C／.NET，原生内容热换与寄存器 match 专项通过。 |
| [Windows 稳定批次 dd2098a](https://github.com/neko233-com/wang/commit/dd2098a006f4ccaa2359dc35b812b91d4e22039e) | NEKO233 x64：VM／默认 PE 按身份各 56,387，四个预期跳过、0 失败／不支持，真实 C／.NET，关联 Task 叶函数错误传播专项通过。 |
| [原生 MSI](docs/validation/windows-x64-compiler-msi-4b341e1.md)、[Hub](docs/validation/windows-x64-hub-views-4b341e1.md)、[Editor](docs/validation/windows-x64-editor-headless-4b341e1.md) | 证据精确绑定 4b341e1：Wang 编译器 x64 MSI 实际建包、只读解包并编译执行；Hub 无窗口实际项目视图；Editor 无窗口 VM / 原生各 42 项和直接生成 GUI PE。没有安装或真实窗口操作。 |

- [x] **S01** 共用部分已检查执行计划：表达式基础运算、分支/循环、调用操作数、赋值次序、构造、模式/字段/序列、数值失败边、部分任务失败控制。见 [语句 IR](docs/executable-statement-flow.md)、[数值行为](docs/numeric-failure-edges.md)。
- [x] **S02** 全宽有/无符号整数语法的已验范围：显式 uint64 数值上下文与 int64 最小值，超范围报可定位诊断；binary32/64 位转换和纯 Wang [endian 浮点包](docs/binary-float.md)按数值规范处理负零、次正规数和 NaN。
- [x] **S03** [受检标量泛型](docs/specialized-scalar-generics.md)已生成真实私有签名，包括限定的具体类方法、单类型参数的同模块无环转发，以及可分别推断两个标量类型参数的自由函数，并实测同型整数加法与位宽回绕；不是任意约束、泛型类、接口派发或无限递归。
- [x] **S04** 已检查的整数内联 Option/Result、Result.Try 和资源清理；私有载荷覆盖 bool 及有符号/无符号 8–64 位宽，窄布局不变，64 位载荷与分支标记分开。不是任意载荷、容器存储或公开 ABI。
- [x] **S05** [SoA](docs/soa.md)、显式 SIMD128 和受限同步读窗口（含受检的跨模块直接只读函数）；固定种子粒子 10,000 帧回放双端一致。不是任意负载确定性或通用容器无分配。
- [x] **S06** [受限任务续体](docs/resumable-task-join.md)真实休眠、取消、清理和进程排空；条件分支、计数回边、受检 break 和单标量累积，都有 Windows VM/PE 证据。计数循环的受检有限选择规则能在同一个 PC 等待两个经核对且不相同的任务；非奇偶序列也通过实测。动态选择及普通 async 通用状态机仍未完成。
- [x] **S07** [热更](docs/hot-reload.md)的版本拒绝、状态回滚、C/.NET 入口；Windows 固定 Demo3D 的新 WNGR1 存档恢复后，6 帧共 408 个 float64 值逐位一致；四类坏输入保持旧活态。不是 BES1 兼容、正式产品存档或通用热更。
- [x] **S08** 真实隐藏宿主演示：固定 Demo3D WGL/D3D12；固定 Demo2D 的 WGL / D3D12 动态精灵和默认 Canvas 粒子均有原渲染器在真实硬件的证据。World 粒子、可见表现和正式应用交付仍未验证。
- [x] **S09** 包锁和受限稳定符号、类型/布局/IR 只读查询；Windows 可选复用已检查的 COFF，仍会重查与重链。不是全链路增量。
- [x] **S10** Windows x64 自链接启动/插件兼容拒绝、可选显式宿主、原生 GUI 子系统与不弹控制台的子进程经过实测。编译产物与有窗口产品行为分别记录。

以前的 Linux 证据只属于其原提交，例如 [c817ca8 双平台本机记录](docs/validation/local-ci-c817ca8.md)；不得把早期 Linux 结果抄到当前 Windows 候选。跨平台继续等待 Windows 功能签收。

- [x] **S11** 私有整数 Result 不装箱，保留完整成功值和有符号/无符号 64 位错误；受检 Result.Try 可跨紧凑/宽布局传播，单次求值并在提前返回时清理。不是通用宽泛型或公开 FFI。
- [x] **S12** 固定 Demo3D 的独立候选引擎装入新归档后，实际交接保留位置、得分和已拾取状态，执行新行为；三类坏候选都保留旧活会话。这是宿主事务原型，不是同 VM 自动更换、BES1/BPK4 兼容或正式客户端发布。

- [x] **S13** 两份计划和现行规格已去掉对退役后端的正向依赖。活跃增量不再要求旧导出方式；历史档案、显式拒绝测试和独立宿主迁移记录保留。

- [x] **S14** 受检 float32x4 寄存器切片：构造、逐路加乘、常量索引取路；VM 与默认 Win64 原生一致，原生确有独立向量加乘指令。暂不承诺自动向量化、融合、公共向量 ABI、装箱、通用存储或跨平台。
- [x] **S15** [紧密嵌套值布局](openspec/changes/archive/2026-12-14-pack-nested-value-structs/verification.md)：内嵌 Pair 的 Point 实测大小 12、对齐 4，直接字段偏移 0/8；Windows VM / 默认 PE 证明按值复制、求值顺序和无别名。上限 16 层 / 4 个标量叶字段；不是固定数组、公开 FFI 或引用成员析构。
- [x] **S16** [受限计时器](openspec/changes/add-windows-task-after-ms/verification.md)：Windows VM / 默认自链接 PE 各用单一的单调时钟计时器调度器；`Task.AfterMs` 实测 0–60,000 ms 字面量、最多 256 个挂起计时器、取消与排空。65 个计时器加一条休眠续体时 PE 线程数 1→2→1；不是托管、热更、任意 delay 或跨平台支持。

- [x] **S17** [部署目标策略](openspec/changes/unify-wang-archive-target-policy/verification.md)：归档部署描述和原生目标三元组严格分开；Windows 实测冷/热宿主和插件入口按同一策略验收，兼容当前移动归档编码，不表示 iOS/Android 已验证。

- [x] **S18** [限定泛型槽](openspec/changes/infer-qualified-generic-free-functions/verification.md)：受限普通自由函数按具体类型实例化；错误的 U → T 在源码拒绝，不包括通用约束或泛型类。
- [x] **S19** [布尔值转整数](openspec/changes/align-checked-bool-integer-casts/verification.md)：八种整数目标均为 false→0 / true→1，且只求值一次。源码 VM、归档和 Windows PE 一致。
- [x] **S20** [反射字段初始化](openspec/changes/prove-reflection-field-defaults/verification.md)：会产生半初始化对象的类在检查阶段或 VM 分配前拒绝，不是通用非空数据流。
- [x] **S21** [源码监听内容失效](openspec/changes/archive/2026-12-14-watch-source-content/verification.md)：同尺寸同时间戳的改动仍重查；未改模块复用，冷／热结果一致，不覆盖归档热更或增量延迟门槛。
- [x] **S22** [退休字段的类型约束](openspec/changes/pin-retired-record-wire-types/verification.md)：真实 C 宿主接受旧字节，拒绝改标签并保留活状态；不是任意迁移。
- [x] **S23** [原生目标配置查询](openspec/changes/centralize-native-target-catalog/verification.md)：CLI 与 AOT 共用目标别名和工具链选择；实测 win64 生成 PE。其余目标只列配置，游戏主机预留。

- [x] **S24** [Unicode 字符串 Trim](openspec/changes/align-unicode-string-trim/verification.md)：原生与 VM 同样识别 25 个 White_Space 字符，只裁首尾并保留 NUL、组合字符和其他边界字节；不改变大小写、归一化或数字解析。
- [x] **S25** [向量布局查询](openspec/changes/expose-float-simd-layout/verification.md)：int32x4 与 float32x4 同为 16 字节、对齐 16、通道偏移 0/4/8/12，具有不同类型标识，不构成外部 ABI。
- [x] **S26** [直接局部 arena 生命周期](openspec/changes/check-ended-direct-arena-frames/verification.md)：End 后的 Get/Alloc 在普通检查报 E_ARENA_ENDED，覆盖分支和回边；不做通用别名或跨函数寿命证明。
- [x] **S27** [浮点向量缓冲区](openspec/changes/checked-float32x4-byte-access/verification.md)：未对齐 16 字节真实 XMM 读取／写入，与 VM 原始位模式逐字节一致；越界不部分写入，不支持裸指针或通用 memview。
- [x] **S28** [源码热更权限事务](openspec/changes/source-watch-policy-transaction/verification.md)：新代码和缩小后的权限一起提交，扩大权限要求重启；失败保留原代码、原权限和状态，不撤销已运行旧任务或已发句柄。
- [x] **S29** [动态计时器](openspec/changes/check-runtime-task-deadline/verification.md)：Windows VM／默认 PE 接受运行时 int32；动态越界返回失败 Task、不注册计时器，类型化状态区分范围或容量；托管、跨平台及通用异步 I/O 仍未完成。

- [x] **S30** [强制常量求值](openspec/changes/enforce-bounded-const-eval/verification.md)：`@ConstEval` 的零参标量函数由同一有界求值器验证；VM 和原生共享常量，副作用、越预算和陷阱编译拒绝，保留实际位置。
- [x] **S31** [单只读字段泛型类](openspec/changes/instantiate-readonly-generic-classes/verification.md)：由标量或字符串构造实参推断真实的类型和 getter；不同声明与类型隔离，错误赋值在检查阶段拒绝，不覆盖通用泛型类。

- [x] **S32** [普通源码 UTF-8 BOM](openspec/changes/preserve-wang-source-encoding-marker/verification.md)：可识别一个文件开头编码标记；格式化保留，字节区间和可见列分别准确。源码、归档与默认 Windows PE 一致。
- [x] **S33** [本地项目清单失败关闭](openspec/changes/reject-unreadable-project-manifest/verification.md)：发现的坏清单或不可读清单不视为缺失；独立源码保留正常行为，热更拒绝坏配置并保留旧代码和权限。
- [x] **S34** [Unicode 17 默认大小写](openspec/changes/pin-default-unicode-string-casing/verification.md)：VM 与 Windows PE 同源表，覆盖一对多和希腊词尾 sigma；没有区域特例或归一化，未使用大小写转换的程序不带表。

- [x] **S35** [固定长度内联数组字段](openspec/changes/archive/2026-12-14-checked-inline-fixed-array-fields/verification.md)：固定 int32／float32 字段置于值结构中，实测大小 12、对齐 4、偏移 0/8，Windows VM 与原生的构造顺序和按值复制一致。仅支持常量索引，不支持独立数组值或动态写入。

- [x] **S36** [VM 弱引用诊断表维护](openspec/changes/bound-vm-diagnostic-weak-registry/verification.md)：十万个短寿命容器不请求快照时，遗留表槽保持在批量上限内，仍保留唯一活槽；释放大批对象后快照准确。不代表 RSS、分配字节或环自动回收。

- [x] **S37** [泛型类的效应标注](openspec/changes/validate-effects-on-generic-class-members/verification.md)：即使类型未实例化，被省略的成员也不能吞掉错误的标注；固定种子 VM／PE 结果一致，不保证取消后返回值或全局调度确定性。
- [x] **S38** [Embed 句柄隔离](openspec/changes/isolate-embed-value-handles/verification.md)：真实 Windows C 宿主拒绝跨引擎和已退休值句柄，保留输出及引擎状态；有效同引擎句柄继续工作，公开 ABI 版本没有变化。

- [x] **S39** [受检双通道等待](openspec/changes/check-windows-channel-select-pair/verification.md)：Windows VM／默认 PE 检查有限的同型整数通道，不消费消息；已等待的任务取消后不返回可用下标。实际 PE 的两个等待周期无额外等待线程。不是通用 select、跨平台或异步 I/O。

- [x] **S40** [Result.Try 的临时强引用释放](openspec/changes/check-result-try-strong-temporaries/verification.md)：已证明不保留的整数读取调用在进入 Ok／Err 分支前释放临时 Rc／Arc，保持求值顺序；未证明的内联所有权拒绝，不扩大 FFI、借用或一般调用承诺。
- [x] **S41** [原生对象缓存等价权限](openspec/changes/canonical-native-policy-key/verification.md)：等价 allow／deny 的重排与重复仍命中而不重新生成，真实权限成员变化仍失效，拒绝优先；实测 COFF／PE 字节一致，不声称达成增量延迟目标。

- [x] **S42** [实际寄存器 VM 切片](openspec/changes/run-checked-scalar-register-programs/verification.md)：已验证的 int64／bool 自由函数使用私有扁平指令，不持有 AST 操作数；实测源码／归档 VM 与 Windows PE 一致，10 次调用中 5 次进入寄存器路径。循环、写入、任务、监听等保留原路径，不是完整字节码 VM 或公开格式。

- [x] **S43** [Weak 升级的局部引用语义](openspec/changes/align-weak-upgrade-rc-authority/verification.md)：从 Arc 降级的 Weak 升级时，VM 与原生都返回共用控制块的局部 Rc；生命周期与计数一致，过期仍为空，不新增跨线程权限。

- [x] **S44** [寄存器 VM 的有符号区间循环](openspec/changes/execute-checked-register-ranges/verification.md)：验证受控回边和所有入边的初始化，实测局部赋值、嵌套 break／continue 和提前返回；Windows 源码、归档与 PE 精确一致。while、无符号区间和 Task 仍不在该路径。

- [x] **S45** [源码监听检查复用](openspec/changes/archive/2026-12-14-checked-source-watch-session/verification.md)：重新验证来源、锁文件和权限后，等价输入复用同一已检查生成；7 模块的本机调试样例，9 次未选配置修改跳过检查。不是长期磁盘缓存或整体 p95 门槛。
- [x] **S46** [具体类的反射字段写入](openspec/changes/check-literal-reflected-field-writes/verification.md)：字面量字段名按实际声明校验类型、宽度和只读权限，输入只求值一次；不存在的字段不修改对象。不是动态反射或未知接收者的保证。
- [x] **S47** [寄存器 VM 的 while](openspec/changes/execute-checked-register-while/verification.md)：布尔条件每轮重新求值，验证器证明条件支配和寄存器初始化；Windows 源码与归档各观察到 16 次寄存器调用，输出与真实 PE 一致。
- [x] **S48** [严格有符号十进制](openspec/changes/parse-checked-signed-decimal/verification.md)：32／64 位按各自边界严格解析，支持定义的 Unicode 首尾空白；VM ／默认 PE 对 68 组无效对照均拒绝，不改变浮点解析。

- [x] **S49** [私有 Windows IOCP 原型](openspec/changes/prototype-private-windows-local-io/verification.md)：专项测试用 32 个待完成读取证明内核完成、父级取消与确认后抑制发布；实测复用一个 reactor，线程和句柄可排空。这是测试中的内核基础，未启用公开语言 API 或通用异步 I/O。
- [x] **S50** [显式 binary32 转换](openspec/changes/preserve-checked-binary32-casts/tasks.md)：向 float32 的显式转换先舍入再允许提升；有符号及无符号整数直接舍入，不经过 float64。三条 Windows 执行路径按位一致，不扩大到浮点算术。
- [x] **S51** [寄存器 VM 的无符号整数](openspec/changes/execute-checked-register-unsigned/verification.md)：uint8/16/32/64 的同宽运算保留回绕、高位比较和除余语义；Windows 源码与归档各观察到 14 次寄存器调用，并与实际 PE 对照。混宽转换不纳入该执行路径。
- [x] **S52** [私有 Windows I/O 的退场](openspec/changes/prove-private-local-io-retirement/tasks.md)：持续的 reactor 提交读写，发起线程退出不再误取消；截止时间、真实外部中止及 IOCP 丢失区分终态，读写分别确认后才释放资源。仅测试内核，尚未公开。
- [x] **S53** [Weak 的非空类型边界](openspec/changes/type-weak-integer-upgrade-option/verification.md)：Weak<int64>.Upgrade 返回 Option<rc<int64>>，Some 复用原控制块，过期为 None，裸 Rc 赋值由检查器拒绝；源码、归档与实际 PE 验证传参和析构。未扩展到任意 Option 引用。
- [x] **S54** [实际语义修改的 Windows 监听基准](docs/watch-semantic-windows.md)：0fe210b 调试版、51 模块、25 次真实值变化都重查，并与冷进程结果逐次相同；重建到发布 p50/p95 为 59/83 ms，写入到观察发布为 144/163 ms。仅该样例，不关闭 P1 全工程门槛。
- [x] **S55** [窄有符号整数的寄存器执行](openspec/changes/execute-checked-register-narrow-signed/verification.md)：int8/16/32 的同宽二元运算保留符号、回绕和最小值除以 −1；Windows 源码及归档各观察到 8 次真实寄存器调用，默认 PE 结果一致。未扩大到混宽与转换。
- [x] **S56** [Windows 原子内存序](openspec/changes/check-atomic-order/tasks.md)：int64 与 bool 在 VM 和 MSVC PE 实际使用指定序；CAS 成功／失败序分开，错误组合先拒绝、状态不变。包含发布／接收并发测试，不代表任意共享写或其它平台已验。
- [x] **S57** [仅启动计时器的程序排空](openspec/changes/drain-timer-only-native-root/tasks.md)：根函数可以丢弃 Task 句柄，进程退出仍须完成计时器；默认 PE 现在与 VM 一致，无任务程序不会引入排空。
- [x] **S58** [受限函数体复用](openspec/changes/reuse-closed-watch-bodies/verification.md)：需显式启用；只重放受限、无外部依赖的 int64 函数体类型结果，声明和整图语义仍重验。固定样例每次复用 392/501 个函数体，100 次实际修改都与冷运行一致，未证明整体延迟收益。
- [x] **S59** [同模块标量叶函数直调](openspec/changes/execute-direct-register-leaf-calls/verification.md)：寄存器值直接传入已验证且不再调用其它函数的叶函数，保持原有调用深度、定位、统计和失败次序；源码与归档实测直调，并与默认 Win64 PE 对照。跨模块、递归及不满足条件的调用保留原路径。
- [x] **S60** [已定型 binary32 的四则运算](openspec/changes/preserve-checked-binary32-binary-width/tasks.md)：两个已定型 float32 的加减乘除先按 binary32 执行，外层提升不改变内层舍入。VM、归档和默认 Win64 PE 按位对照；真正混合宽度和字面量仍沿既有规则。不是 FMA、SIMD 或归约契约。
- [x] **S61** [原生 UTF-8 错误位置](openspec/changes/native-utf8-byte-error-offset/verification.md)：字节缓冲或视图转换为字符串失败时，Windows VM 与实际 PE 报告同一个相对字节偏移；十六组无效对照，合法的 NUL、组合字符、补充平面字符保持原样。不是通用文件或字素契约。
- [x] **S62** [Task 私有生命周期基线](openspec/changes/observe-private-task-lifecycle-baseline/verification.md)：普通任务的通道同步与根排空在 VM／同一 Wang 对象的 PE 上区分待完成工作与注册表终态；排空后无待处理工作、仍保留 129 条终态记录。不是活别名计数，也未实现回收。
- [x] **S63** [万帧回放的首个可见分歧](openspec/changes/diagnose-particle-replay-first-frame/verification.md)：同一显式相位在源码 VM 与默认 Win64 PE 产生逐字节一致的 10,000 条坐标记录；不同相位定位第 1 帧，中途改动定位第 5,000 帧。仅验证样例可观察的加权坐标，不是通用状态确定性。
- [x] **S64** [Task 终态解除调度父引用](openspec/changes/detach-terminal-task-scope-edges/verification.md)：子任务完成通知被消费时解除自己的父引用；嵌套完成、别名、晚取消和子失败在 Windows VM／默认 PE 实测。仅移除终态的调度引用；没有回收注册表记录或启动参数。
- [x] **S65** [单项目检查的 JSONL 诊断](openspec/changes/emit-single-project-check-jsonl/verification.md)：错误流不再混入普通文本；保留原位置、字段、行顺序和退出码。文件或配置错误也仅输出一条无位置的 JSON 诊断；不改文本模式或单文档 JSON 查询。
- [x] **S66** [按值 float32x4 的 NoAlloc](openspec/changes/noalloc-float32x4-values/tasks.md)：仅已有按值 SIMD 运算获准；Windows 原生位置积分的 Wang 堆计数为 0，对照创建对象确实有分配。仍拒绝经调用读写 SIMD 缓冲区，不代表进程零分配或浮点确定性。
- [x] **S67** [离线路径依赖锁的一致性](openspec/changes/validate-local-path-dependency-locks/verification.md)：get／update 和 check 校验所选子项目锁；失败不改写父子锁，纯路径项目不创建或改写根锁。Windows 两个本地项目实测，保留混合 Git 锁行为及路径不可冒充固定身份。
- [x] **S68** [只读局部紧密值数组](openspec/changes/local-packed-pod-record-arrays/verification.md)：嵌套值结构按 12 字节步幅存储，2／8 项分别为 24／96 字节有效载荷；源码、归档和默认 Win64 PE 验证按值取出与越界。已验场景原生 Wang 堆分配为零，VM 预热后不扩容；不支持通用动态数组、写入或逃逸。
- [x] **S69** [普通 Task 启动的参数顺序](openspec/changes/observe-checked-ordinary-task-invocation/verification.md)：Windows VM／默认 PE 核对标量及 Arc 参数只求值一次、按源码顺序；借用参数在工作期间相对多一份持有，新的直接参数没有额外外部持有，Join 后回到原基线。不代表绝对计数一致、拒绝路径或回收。
- [x] **S70** [局部紧密值数组整行替换](openspec/changes/replace-packed-pod-record-rows/verification.md)：var 局部定长数组先求右值，再求有符号下标，确认边界后只写目标行的 12 字节；VM／归档与实际 Win64 PE 对照验证，旧副本和相邻行不变。无公开数组 ABI、复合赋值或逃逸。
- [x] **S71** [所选导入文件读错的定位](openspec/changes/locate-selected-import-io/verification.md)：导入无法打开或读取时，保留指向实际导入语句的文件、字符列和半开 UTF-8 区间；Windows 嵌套导入及本地包入口专项通过。根入口错误仍无位置，未改 JSON 版本。
- [x] **S72** [普通 Task 捕获的编译计划](openspec/changes/plan-ordinary-task-captures/verification.md)：Win64 现用同一有序计划区分已核对标量、借用 Arc 保留和自有 Arc 转交；已有默认 PE 与本地目标对象逐字节不变。未调整拒绝、清理、回收或其它 Task 路径。
- [x] **S73** [同型泛型标量比较](openspec/changes/specialize-checked-scalar-equality/verification.md)：有限普通泛型相等／不等按具体标量生成，Windows VM、归档和实际 PE 复用普通浮点比较，正确区分 NaN 并认正负零相等。拒绝不受支持的混宽等输入；不开放任意泛型。
- [x] **S74** [Math.Round 的原始半值比较](openspec/changes/round-original-binary64-fraction/tasks.md)：比较原始小数部分，避免先加半值造成错进位；保留负零、不误改已为整数的大数。源码、归档与 Win64 PE 按位核对；不改其它 Math 或浮点提升规则。
- [x] **S75** [CLI 归档监听按内容识别](openspec/changes/archive/2026-12-14-archive-watch-content-identity/verification.md)：Windows 上仅变更时间戳不会重启；修改同大小同时间戳的归档可生效，不兼容候选保留原状态，恢复可更新。只涉及 CLI 归档监听，不改变宿主／移动接口或保证总体热更开销。
- [x] **S76** [受检普通 Task 叶函数失败](openspec/changes/recover-checked-ordinary-task-leaves/verification.md)：特定无捕获调用在 Windows VM／默认 PE 先清理已初始化 Arc 再公布 Failed；未关联的父任务仍可完成。普通未获证明调用仍走原路径，未统一所有 Task 错误，未开放公开 ABI 或回收。
- [x] **S77** [原生玩家按归档内容热换](openspec/changes/native-player-archive-content-identity/verification.md)：实际默认 Win64 玩家不因只改时间戳重启，相同时间戳和大小的新包能接管，不兼容包保留旧会话。仍保留 NativePlugin 校验、一次性入口和原 ABI；未验移动端。
- [x] **S78** [寄存器标量 match](openspec/changes/execute-checked-register-match/verification.md)：有限的整数／布尔、末尾无守卫通配和已受检的守卫共用 MatchPlan。主体只求值一次，未选分支不执行，错误不重跑；测试中源码和归档各有 16 次寄存器调用，输出与实际默认 PE 一致。未扩展任意模式或公开字节码。
- [x] **S79** [受检关联 Task 的失败](openspec/changes/recover-checked-scoped-task-leaves/verification.md)：Windows 上符合条件的 LaunchScoped 叶函数把 Failed 汇入父任务而不取消兄弟；父级随后取消时，等待的兄弟收到取消，父级仍保留此前的失败。相同叶函数的普通 Launch 保持无关联，未扩大到通用取消竞态、所有任务或公开 ABI。
- [x] **S80** [受检浮点除余不会 panic](openspec/changes/prove-nontrapping-float-divrem/tasks.md)：NoPanic 接受已检查的 float32／float64 除法、取余及局部复合赋值；IEEE 无穷／NaN 等既有结果不变，整数未知除数、NaN 有序比较及调用副作用仍分开检查。Windows 源码、归档与默认 PE 位结果一致。
- [x] **S81** [只读字节窗口的标量 match](openspec/changes/admit-checked-match-in-read-windows/verification.md)：现有受检窗口读取器复用精确的整数／布尔 MatchPlan，静态审查所有语法分支及守卫，要求末尾无守卫通配。Windows 源码、归档和默认 PE 输出一致；同一缓冲区的 64 次匹配不增加 Wang 原生分配计数。未扩大借用、布局或公开 ABI。
- [x] **S82** [词法关键字契约](openspec/changes/pin-canonical-keyword-contract/tasks.md)：锁定 29 个保留拼写、`val` 与 `let` 共用标记、`go` 保持标识符、`func` 只在相应语法位置作为可选标记。十个数值短名仍提示规范全称；Windows VM／默认 PE 正例一致，六个非法输入的诊断逐字节相同。没有改变调度或语言语义。
- [x] **S83** [源文件热更：首次缺失依赖恢复](openspec/changes/recover-missing-local-watch-import/verification.md)：在同一目录补存可解析的本地 `.wang` 依赖，可从原失败尝试触发重新加载；候选检查失败时保留原 VM 和热状态，删除依赖边后不持续探测旧文件。只监测符合条件的缺失叶文件是否出现，不扩大包、Git 或目录监测。
- [x] **S84** [match 的空 Option 推断](openspec/changes/contextual-none-match-results/verification.md)：没有显式预期类型时，已受检的空 `Option.None()` 从其他一致的标量 `Option` 分支取得载荷类型，不依赖分支顺序，也不提前执行守卫或结果。单独／全空仍默认 `Option<bool>`；冲突类型及非法调用保留诊断。Windows 源码、归档和默认 PE 对拍一致。
- [x] **S85** [私有命名载荷枚举](openspec/changes/execute-private-named-payload-enums/verification.md)：同模块私有同步函数支持 2–16 个 `Case()`／`Case(int32)` 变体、构造、传参与返回；受检匹配共用名义类型、标签、绑定和穷尽检查。Windows 源码、归档与默认 PE 一致；无打印对照中 Wang 原生堆分配计数为零。不开放公开 ABI、集合存储、异步传递或热更状态布局。
- [x] **S86** [同一工程内导入命名载荷枚举](openspec/changes/import-local-named-payload-enums/verification.md)：受检的直接相对源码导入可以共享可见枚举的构造与匹配，同一声明的别名保持相同名义类型。Windows 源码、归档、默认 PE 输出一致，裁掉仍被使用的定义模块时拒绝生成。未开放跨模块载荷传参、包导入或宿主 ABI。
- [x] **S87** [工作区测试归属](openspec/changes/archive/2026-12-14-scope-workspace-test-ownership/verification.md)：`test --all` 的 VM、原生和分组列举共享成员归属。父子各一条只运行两条；严格模式中无自有测试的父包失败，子包仍独立运行一次。普通目录／单文件、锁和依赖解析不变。
- [x] **S88** [Wang 标准库的 float32 大小端字段](openspec/changes/binary32-endian-fields/verification.md)：四个纯 Wang 接口读写固定四字节，保留负零、次正规值和无穷；数值 NaN 规范化，原始位可用整数接口原样传输。Windows 源码、归档与默认 PE 一致，非法窗口拒绝写入，既有 float64 和整数接口不变。
- [x] **S89** [同工程源码公开函数传递载荷枚举](openspec/changes/call-source-public-payload-enums/verification.md)：已受检的直接文件导入可同步按值传入及返回同一可见名义枚举，包括只返回枚举的工厂。Windows 源码、归档与默认 PE 一致；载荷函数保留编译内本地符号，C 宿主调用在副作用前拒绝。未开放包、宿主 ABI、任务或间接调用。
- [x] **S90** [CSV 多行批量编码](openspec/changes/add-csvstream-batch-encoding/verification.md)：`encode_rows` 复用单行规则，保留行序、引号、Unicode、尾空列和 CRLF，空表输出空串；全部行只拼接一次。Windows 源码、归档、默认 PE 一致，非法参数仍拒绝，不修改读取器。
- [x] **S91** [布尔和 uint32 命名枚举载荷](openspec/changes/type-named-enum-bool-uint32-payloads/verification.md)：沿用私有 64 位表示，匹配先检查标签，再按声明类型绑定；无载荷、`false`、零与最高位全部区分。Windows 源码、归档、默认 PE 对拍，已受检的源码跨文件传参及原 int32 保持正确。未扩大公开 ABI 或归档格式。
- [x] **S92** [CSV 读取成功后的终态](openspec/changes/preserve-csvstream-finish-success/verification.md)：成功结束后迟到的非空或空输入仍报告 `finished` 和原位置，但之后再次结束仍是空成功。最后一行只产生一次，结束前真实语法、截断和限额错误仍保留。Windows 源码、归档与默认 PE 一致。
- [x] **S93** [四路浮点有序比较与选择](openspec/changes/compare-select-float32x4/verification.md)：受检比较生成 `int32x4` 的 -1／0 掩码，任一路 NaN 先报错；选择按非零掩码取整路，保持实参从左到右各求值一次。Windows 源码、归档与默认 PE 对拍，NEKO233 实物反汇编确认打包比较／选择；未改变 ISA 选择或公开 ABI。
- [x] **S94** [任务内创建本地计时等待](openspec/changes/resume-locally-produced-deadline/verification.md)：受检可恢复任务的起始片段只创建一次局部 int32 计时器，并在已发布作用域中挂起等待；等待期间不占工作线程，取消时清理计时与任务且不运行后续片段。Windows 源码、归档、默认 PE 及受控探针通过。未开放普通 async 入口迁移、任意任务生产或 I/O。
- [x] **S95** [Win64 单调微秒与静默 SoA 观测](openspec/changes/observe-quiet-soa-frame-loop/verification.md)：默认 PE 支持现有 `Time.NowUs`，只在使用时保留 QPC/QPF；同一原生程序初始化与静默万帧计数相同，计时开销单列。这不是整个运行时零分配、硬实时保证或跨端验收。
- [x] **S96** [整数实参的泛型推断](openspec/changes/infer-contextual-generic-integers/verification.md)：同一槽位的已知整数类型可为字面量提供上下文，保持准确的符号和位宽，与实参顺序无关。越界及不同实参类型仍拒绝；Windows 源码、归档与默认 PE 一致。
- [x] **S97** [纯 Wang 总进度工具](openspec/changes/report-weighted-plan-progress/verification.md)：`tools/progress` 用明确评分计算各域加权估算，另列同 SHA 的自带 Windows 验收记录，不用通过数推算总进度。实际 Windows 源码、归档与默认 PE 输出一致。
- [x] **S98** [直接执行的首个失败回归](crates/wang-cli/tests/native_first_failure.rs)：普通源码 VM 和默认 Win64 单独执行的程序在首个数值错误处停止，无后续参数或被调函数效果。只增强既有语义的回归证据，原生 `@test` 继续执行问题尚未关闭。
- [x] **S99** [单次源码运行的 JSONL 诊断](openspec/changes/fix-source-run-jsonl/tasks.md)：显式 JSON 格式下源码单次运行的查找、检查、初始化与运行时错误可被逐行解析，保留程序输出与退出码；不改变 watch、归档或默认文本模式。
- [x] **S100** [写入调用方缓冲区的 Wang 分帧](openspec/changes/write-framing-into-buffer/verification.md)：大小端定宽及 varint 前缀沿用原有线格式，短窗口失败不改写目标。Windows 源码、归档及默认 PE 对拍。
- [x] **S101** [多成员工作区的显式输出隔离](openspec/changes/isolate-workspace-build-outputs/verification.md)：`build --all -o` 为成员分配确定性独立输出，包含同名包。工作钩子前拒绝不能使用的目标。普通单成员与默认输出保持不变。
- [x] **S102** [归档热更仅在实际提交后报告生效](openspec/changes/confirm-archive-reload-commit/verification.md)：坏候选不报告生效并保留旧程序，后续合法候选提交时才报告。已验证 Windows 同一运行进程的行为；未重写迁移语义。
- [x] **S103** [宿主模块路径消歧](openspec/changes/resolve-embed-module-paths/verification.md)：显式模块路径优先，短文件名只在唯一时可用；歧义立即拒绝并保留宿主输出与应用状态。真实 Windows C 入口验证；不改变 ABI 布局。

## 换机交接

> 这是迁移到 Foshan 前后的交接快照，保留当时未随主仓迁移的状态。旧停机、换机和运行步骤已经失效，不再执行。

## 12. 换机接手清单（本轮十包后停止）

本轮是交接点，不是 Windows 功能签收或五平台发布。当前总进度加权估算 **约 49%**，Windows 语言核心 **约 67%**，其余四个平台本轮正式验收 **0%**；按 §0 权重，最新能力域估分为 73／62／48／63／0，底座 **1/25** 项整体验收，未关闭的继续按 §2。不要把本机回归数量或 P01 私有原型记成正式功能完成。

### 本轮交付与未完成

- [x] P02 微秒时钟/安静 SoA、P03 独立原生首错回归、P04 Wang 调用方缓冲区分帧、P05 工作区输出隔离、P06 泛型字面量推断、P07 热更生效反馈、P08 宿主模块路径、P09 JSONL 诊断、P10 纯 Wang 进度工具：对应 §3 S95–S103，各有本机专项证据，在同一候选跑一次整仓验收后推送。
- [x] P01 私有类型化异步原型的验证、源补丁和迁移说明已交接：[正式语义迁移说明](docs/ordinary-async-migration-proposal.md)、[源补丁和复验方法](docs/handoff/private-typed-async/README.md)。
- [ ] P01 正式普通异步启动和类型化 await：仍未合入产品路径。
- [x] P03 [原生同步用例首错与恢复](openspec/changes/propagate-native-case-failure/verification.md)：保留首因与已初始化资源的清理，不执行失败后的副作用，同一测试进程继续下一例。异步任务隔离、机器异常和逐例超时不在本次范围。

### 下一台电脑的顺序

1. **从远端 main 接手。** 在下一台机器获取 main（已有干净克隆用 git pull --ff-only），先用 `git status --short` 确认工作树干净；用 `git rev-parse HEAD` 对照 `git ls-remote origin refs/heads/main` 的 SHA。不要复制旧机器的 target、build、Git worktree 或缓存。按 AGENTS.md 准备仓库固定的 Rust/MSVC 与 PowerShell，再用对应源码脚本重建 Windows AOT 运行时；有疑问先跑相关 smoke，不需要为接手机械增加整仓回归。
2. **先关闭普通异步的核心子集（§2 tasks、§5 C02）。** 用迁移清单把已证实同步的示例改成 fn 或显式阻塞操作，不留永久第二套语义。先实现类型化的直接排队/返回、一个受检等待与结果交接；源 VM、冷归档、实际 Win64 PE 均要证明成功、失败及取消，挂起不占 worker，作用域取消和子任务排空后才发布结果。再扩展跨 await 的局部、通道背压、真正异步 I/O 和热换在途帧；没有闭环不勾整项。原生测试的失败传播要能在原用例结束后运行下一例，同时保住首个错误；不得靠为每个正常用例启动进程来修复。
3. **并行关闭 Windows 语言和运行时契约（§2、§5 B/C/D）。** 优先补通用值/引用与生命周期、泛型/反射、完整可执行 IR 和诊断、并发任务与原子序、真实热换代际回收/状态 schema、裁切/宿主 ABI 和确定性。每一项写明旧证据、剩余范围、受检正反例和可复验的真实 Windows 双端具体产物。NoAlloc、尾延迟和无追踪式 GC 停顿分别证明。
4. **并行收口 Wang 源码的库与工具（§5 A/E/F/G）。** Rust 底座不自举；必要平台原语保留底层，其余标准库、官方二方库、上层工具和应用逻辑用 Wang 写，不能用薄包装充当迁移。按独立库的真实消费者、权限、构建/重建、裁切、离线锁、错误与恢复逐项补齐。工具先复用正式前端、版本化诊断和测试发现，已证的进度工具可用来计算估算。
5. **Windows 完整签收后才开其他四端（§5 H、§8–10）。** 先同一候选收齐 Windows 功能、长稳、错误/取消、可复现制品与正式硬契约，再统一验证本机 macOS、Kiri/Docker Linux 静态 musl、iOS/Android ARM64 实机。Android 到时核对真实项目产物 ELF/包对齐与 16 KB 真机运行；iOS 分开核对当前 SDK/商店、目标部署和真机。只为游戏主机预留接口，不核验主机或 Web。签名、上架、发行仍需单独授权。
6. **交付方式。** 本次换机后的规则见 §13：并行工作包先做局部组测试，功能和重构全部完成才跑整仓。阶段提交与最终生产签收分别标注，不跑日常 GitHub Actions。

### 未随 main 迁移的本机状态

- [x] 主仓 `main` 与 P01 源补丁已交接；十包验证基线是 [`ef76048`](https://github.com/neko233-com/wang/commit/ef76048f9e60138d8f331e1cd03bc12a56c9a8d3)。本轮仅维护忽略规则与计划，不增加功能进度；不把后续文档提交当成重新跑过 Windows Stable。
- [ ] 独立库：NEKO233 的 `wang-cache`、`wang-guava`、`wang-mysql`、`wang-redis` 均有未提交源码或测试。主仓只追踪 [目录清单](libraries/libraries.json) 和 [说明](libraries/README.md)；拉取主仓不会带走这些改动。换机前保留原盘，等独立仓写入获准后再逐库审查差异、验证 VM / Win64 原生及实际消费者，按各自仓库提交与推送。MySQL、Redis 的真实服务验证与离线协议用例分开，不把本地 smoke 当正式验收。
- [ ] 旧实验树和暂存：嵌入迭代器字符串、Task 门禁耗时、原生测试失败传播、原生缓存各有本机草稿；先对当前 `main` 与相关正式契约去重，再按优先级复现有用的部分。其他旧运行时实验和两份旧 stash 原样留在旧机，不自动套用；不要恢复退役后端、旧二进制或未验收的实现。
- [ ] 若接手编辑器，使用 `git submodule update --init -- editors/jetbrains editors/openidea editors/typescript editors/vscode` 拉取主仓固定的提交。注册项目按需初始化；独立官方库使用 `pwsh -NoProfile -File ./scripts/sync-libraries.ps1`，没有复制本机修改的作用。

### 换机后开工勾选表

按下表执行并在满足退出条件时打勾；具体合同仍以 §2、§5、§8–10 为准，不重复维护另一套进度。

- [x] **0.** Foshan 的干净基线为 `5a1b905`，Rust 1.100.1／VS 2022 MSVC 14.44。源码 CLI 和运行时在本机重建后，`examples/hello.wang` 的源 VM 和真实 Win64 PE 都输出 `hello wang, total = 10`。只做冒烟，未跑整仓。编辑器或独立二方库按需准备。
- [ ] **1.** P01 普通类型化异步：先实现直接排队与类型化结果。源 VM、冷归档、Win64 PE 对照成功／取消／失败、挂起不占线程、scope 排空；再扩大语义覆盖。
- [x] **2.** P03 原生同步用例失败传播：VM 与真实 Win64 PE 对照首因、禁止后续副作用并在同一进程继续下一例。OS 异常、挂死与异步隔离仍未签收。
- [ ] **3.** Windows 语言契约：收口类型、布局与生命周期、泛型与反射、可执行 Typed IR/诊断、运行时任务与原子序；用正例、边界、拒绝用例及真实 VM/PE 记录签收。
- [ ] **4.** Windows 运行模型：热换回滚、在途与旧代回收，宿主 ABI／裁切与增量确定性；按 §9 分别证明分配、帧尾延迟与长稳。
- [ ] **5.** Wang 库、工具与消费者：先随语言主线签收必要的 stdlib、工作区/依赖及诊断工具，再验独立库、实际服务和最小宿主消费工程。BlackEngine 产品不作语言前置。Rust 编译器不自举。
- [ ] **6.** Windows 功能与重构落地后才跑整仓 Stable 和相应门禁；签收后再跑 Kiri/Docker 静态自包含 Linux、真实 macOS、iOS/Android 真机矩阵。日常不跑 GitHub Actions。
- [ ] **7.** 按 §10 单独验收正式发行，平台签名／标签／上架另行授权；游戏主机仅预留接口，不纳入验收。

## Foshan 批次

> 以下原 §13 从早到晚记录各批次；百分比只对当时的估分有效。查找具体变更时同时阅读所在批次的失败与未验边界。后续批次按时间追加在旧版远景之前。

## 13. Foshan 开发与最终生产签收

- **开发机与车道。** Wang 开发只在 Foshan 的指定工作树及其隔离车道。标准 Git 与 MSVC 从本机读取；若 PATH 中 Git 包装器不支持命令，使用已安装的 Git for Windows。独立模块同时开工；共享定义先冻结接口和文件所有权，先合底层再合消费者。使用 GPT-6.3 Astra，目标并发上限 20；受实际容量、依赖和硬件约束，空位释放后补下一包，不开重复车道凑数。
- **开发期。** 每包先修源和对应契约，运行受影响的局部测试组、记录命令／SHA／通过／失败／跳过和未承诺范围。同一候选上的相关组可合并复用编译产物；不跑全 workspace、整仓 Wang VM/native 或跨平台矩阵。未经整仓验收的阶段提交不得标为生产稳定。
- **最终期。** 所有 Wang 功能与必要重构落地后，才冻结 Windows 候选，按 §2、§5、§8–10 收齐整仓、压力、长稳和真实产物证据。Windows 签收后，Linux 用 Kiri/Docker 静态 musl，macOS 用真实 Mac 和对应 SDK／CPU，移动端用 ARM64 真机。五类 OS 证据各自算，不以编译成功替代运行或安装。以必做清单关闭及正式验证证明 100%，不是单纯测试数量；估算仍按 §0，范围变更注明，不把历史数据当新机结果。
- **产品边界。** 可用小型宿主验证真实 C／.NET、运行时热换、裁切和 ABI，但不提前开发引擎。Wang 达到生产稳定后才进入 BlackEngine 和 Editor；Windows 使用独立 Windows 版本，直接启动引擎／编辑器，工作流参考 Godot。BlackEngine-Hub 不再维护、不进验收、不依赖它启动或安装；历史代码与证据保留，不动其他仓库。
- **进程与资源约束。** 所有会启动后台进程的局部组都设超时与 `finally`／RAII 清理，等待退出并复核本批拥有的进程树；以启动时取得的句柄，或 PID、启动时间和独立工作树共同认定归属。禁止按进程名批量杀进程，未能确认归属的交由维护者。重型 Cargo 组先以每车道 2 个编译 jobs 并按资源排队，测试和编译不同时机械占满所有核。

### Foshan 首批局部交付

加权估算 **49.42%（约 49%）**、Windows 语言核心 **68.38%（约 68%）**、其余四平台本轮正式验收 **0%**；按 §0 权重记录 74／63／49／64／0。全契约进度仍为 **1/25**；正式普通类型化 async、原生测试进程失败传播和整仓验收还未关闭。

- [x] [VM 受检 Join 的终态保留](openspec/changes/preserve-vm-resume-outcome/verification.md)：内部不再过早把完成、失败、取消和环拒绝压成同一布尔；不改变公开返回，不开启普通类型化 async。
- [x] [同步调用方迁移第一段](openspec/changes/migrate-synchronous-wang-callers/verification.md)：五个纯 Wang 文件不再使用伪异步语法；两份契约样例和所有真正可挂起的用例保留。
- [x] [字符串／字节转义报错定位](openspec/changes/locate-literal-escapes/verification.md)：精确定位原 UTF-8 上的非法转义，覆盖 BOM、多字节字符及插值，不改语法。
- [x] [热更恢复无效 UTF-8 新依赖](openspec/changes/recover-invalid-utf8-watch-import/verification.md)：只修复新依赖后可在同一进程重载，未纳入语法缓存的失败字节仍参与观察。
- [x] [UTF-8 调用方缓冲区](openspec/changes/utf8-buffer-windows/verification.md)：新增纯 Wang 标量写入、区间读取和流式区间校验，非法窗口不部分写入。
- Foshan 局部组合验证：三个 Rust 测试组共 103 通过、0 失败、1 个预期忽略；三个 Wang 文件在 VM 和实际 Win64 PE 各 14 通过，0 跳过、0 不支持。五个变更规范各自通过严格验证。局部 VM／PE 组带期限，完成后无新增运行中的 Wang 进程。不代表整仓、跨平台或发行签收。
### Foshan 第二批局部交付

按 §0，能力域估算 75／66／51／66／0，即**总进度 51.03%，Windows 核心 70.40%，其余四平台本轮正式验收 0%**。整体验收仍是 1/25 项基础契约；P01 正式普通类型化异步、Windows 整仓以及最终发布仍未签收。

- [x] [原生同步测试首错恢复](openspec/changes/propagate-native-case-failure/verification.md)：同一个 PE 内继续下一用例，不为每例启动进程；与 VM 核对首因、初始化失败和资源释放。
- [x] [Windows 测试进程回收](docs/validation/windows-x64-resumable-process-limits.md)：构建、执行、标记、输出排空与等待退出均设期限；只操作本批私有的作业与进程句柄。进程加入私有作业前仍有一个启动竞态，不把该脚本当成隔离边界或宣称任意子进程都能拦截。
- [x] [冷归档重检任务等待与活跃局部](openspec/changes/prove-cold-continuation-recheck/verification.md)：按归档本身重新绑定任务目标和 spill，不复用旧投影；不代表普通 typed async 已启用。
- [x] [稳定原生对象清单](openspec/changes/stabilize-runtime-asset-manifest/verification.md)：排序、相对路径、转义与缺失的 Windows 运行时对象提示；不自动切换到 VM。
- [x] [VM 反射字段检查](openspec/changes/resolve-dynamic-field-write-identity/verification.md)：按真实类身份执行字段与只读检查，未知对象显式拒绝；未扩大 native 动态反射。
- [x] [Git 锁消除歧义](openspec/changes/reject-ambiguous-git-lock-rows/verification.md)：相同依赖与来源的重复锁记录在访问缓存前拒绝；保留本地路径优先。
- [x] [纯 Wang 定宽整数编码](openspec/changes/put-fixed-width-integers/verification.md)：1–8 字节、有符号与无符号、LE／BE 写入调用方缓冲；无法写完整时拒绝且不改目标。
- Foshan 合批局部组合：Rust 32 通过，Wang VM 和默认 Win64 PE 各 22 通过，另有进程管理 5 项与真实可恢复任务 VM／PE 各 2 个夹具；六个变更各自通过 OpenSpec 严格检验。全部局部组无新增残留 Wang 进程。未运行整仓、跨平台或 GitHub Actions。

当前并行写代码与编译分开调度。连接或内存不稳定时，重型 Cargo 组最多同时启动两个，每组从 `-j 2` 起；其余已准备测试排队，不降低语言开发车道数。

### Foshan 第三批局部交付

按 §0，估算 76／68／52／67／0，即 **总进度 52.06%，Windows 核心 71.91%，其余四平台本轮正式验收 0%**。整体验收仍是 1/25 项基础契约；P01 正式普通类型化 async 仍不勾选。

- [x] [编译期防止异步返回值被丢弃](openspec/changes/protect-async-worker-results/verification.md)：按已解析的声明令返回值类型可查，拒绝会丢弃结果的不受支持调用形式；不改当前 Unit 续体或启用通用类型化结果。
- [x] [保留 Windows 原生任务终态](openspec/changes/preserve-windows-resume-outcome/verification.md)：任务登记先后与排空路径都保存终态，只在现有受检 Join 处投影旧 Bool。未更改公开 ABI，未交付通用结果载荷。
- [x] [热更入口原子预检](openspec/changes/preflight-restartable-hot-entry/verification.md)：无有效入口的应用候选被拒绝且保留活动项目；具名宿主库仍可独立执行，后续合法版本可接手。复验包括 32 轮换代的已退休、被替代和被拒绝项目释放，不等同长期压力。
- [x] [纯 Wang CSV 处理限额](openspec/changes/bound-csv-chunk-and-row/verification.md)：每块先按字符数限额，超限后可继续重试；输出按引用转义及分隔符成品大小预检（字符上限，不是字节或 NoAlloc 承诺）。
- [x] [Foshan 子进程先隔离再启动](docs/validation/windows-x64-resumable-process-limits.md)：在实测的 pwsh 7.7／.NET 11 上先挂起，加入并验证私有作业后才放行；不允许入组失败后偷偷执行。缺少这组接口的旧版本保持明示限制。
- Foshan 合批：13 项 Rust 局部测试、CSV VM／PE 各 15、真实任务 VM／PE 各 5 组及四项严格变更规范通过。专测确认 128 个挂起帧不增加执行线程数且线程身份不变，两个组合验证均无新增 Wang 残留。未运行整仓、跨平台或 GitHub Actions。

### Foshan 第四批局部交付

按 §0，能力域估算 77／69／53／67／0，即 **总进度 52.76%，Windows 核心 72.91%，其他四平台本轮正式验收 0%**。整体基础契约仍为 1/25；未计入隔离原型与跨平台。

- [x] [VM 只消费一次受检 Join 交付](openspec/changes/guard-vm-await-delivery/verification.md)：过期、重复、错位或缺失的恢复结果不能回退成同步成功；保留既有取消和作用域排空。不是公开的类型化任务接口。
- [x] [纯 Wang VFS 相对键](openspec/changes/validate-virtual-path-keys/verification.md)：限制原始与合并后的 UTF-8 长度，拒绝根之外与有歧义的名称；只定义词法逻辑路径，不等于宿主权限。
- [x] [Win64 PE 展开记录裁切](openspec/changes/trim-dead-packed-unwind-edges/verification.md)：仅保留活代码归属与确实引用的展开表项；真实合成 COFF 经默认链接器生成 PE，检查节、引用和保留的导入，不将夹具裁切量当作商业程序体积收益。
- Foshan 合批局部验证：任务 12 通过、1 个预期忽略；COFF 5 通过；VFS 源码 VM 和原生 PE 各 8 通过，0 失败或不支持；三个变更 OpenSpec 严格验证通过，未新增残留 Wang 进程。未运行整仓、跨平台或 GitHub Actions。
- [ ] P01 普通类型化异步的最小 `int32` 子任务在另外的隔离候选已验证源码 VM／冷归档／真实 Win64 PE 输出一致，默认版拒绝实验归档。本批未启用、未推送实验代码，仍需失败与取消、ABI 迁移及更广的正式契约。

### Foshan 第五批局部交付

按 §0，能力域估算 77／70／54／68／0，即 **总进度 53.34%，Windows 核心 73.42%，其他四平台本轮正式验收 0%**。整体基础契约仍为 1/25；未把迁移清单或实验功能算作已发布的能力。

- [x] [锁文件热更基线](openspec/changes/bind-watch-baselines-to-validated-locks/verification.md)：用本次实际验证的锁字节或明确缺失状态建基线，不把稍后读取的未验证内容误报为已接受。也处理 Windows 已校验的 canonical 缓存根。
- [x] [保留配置数字原文](openspec/changes/preserve-config-number-text/verification.md)：显式启用时，`4.20`、超 64 位数量等原样进入 JSON 字符串；文档、行预算提前检查并可重试。默认解析及旧订单调用行为不变。
- [x] [普通异步迁移清单与回退](docs/ordinary-async-cutover.md)：29 个续体文件、57 处启动、109 处等待。登记通道转交、丢弃句柄、恢复体再次启动、祖先环和归档隔离；只通过源码清单审计，行为门槛仍未签收。
- Foshan 合批局部组：Windows 锁基线 4 项通过，配置与旧订单例的 VM／默认 PE 各 14 项通过，三个规范分别严格校验，未新增残留 Wang 进程。未运行整仓、跨平台或 GitHub Actions。实验类型化异步留在隔离开发。

### Foshan 第六批局部交付

按 §0，能力域估算 78／70／55／68／0，即 **总进度 53.81%，Windows 核心 73.91%，其余四平台本轮正式验收 0%**。整体基础契约仍为 1/25，不把异步隔离验证计成公开能力。

- [x] [相对文件的工程发现](openspec/changes/anchor-relative-source-project-discovery/verification.md)：从子目录用裸文件名、包根用嵌套路径或直接使用绝对路径，都发现同一最近工程和有效授权、依赖及锁。坏近端清单显式失败；无清单的独立源码保留旧行为。从 Windows 真实路径验证冷编译输入的指纹一致。
- [x] [进度条大计数边界](openspec/changes/saturate-cli-progress/verification.md)：增减先夹到 `[0,total]`，百分比和宽度按确切整数截断，不溢出；正常有效范围显示不变。VM 和原生 PE 都复验原 256 项矩阵与 9 项手写用例。
- Foshan 合批局部验收：工程发现 5 项、CLI VM 和默认 Win64 PE 各 265 项全部通过；两项规范严格检查通过，未新增 Wang 残留。不代表全量、跨平台或发布签收。
- [ ] 隔离分支的 Unit 用例已验证源码、冷归档、Win64 PE 各 100 次完成/取消竞争并每轮 Arc 回基线，三种名义终态另由实际 VM/PE 单项验证；未启用或推送该实验，下一批仍需迁移多种捕获、容量和失败闭包。

### Foshan 第七批局部交付

按 §0，能力域估算 78／71／56／68／0，即 **总进度 54.29%，Windows 核心 74.42%，其他四平台本轮正式验收 0%**。完整基础契约仍为 1/25，未将 B1 设计或隔离异步算作主线交付。

- [x] [库构建沿用所选模块策略](openspec/changes/preserve-library-build-profile/verification.md)：`build --mode lib --profile` 与 `check --profile` 按同一配置判定。未知或拒绝 profile 不产生包；默认专用构建行为及归档格式不变。
- [x] [RPC 回复预算和连接收尾](openspec/changes/bound-rpc-replies/verification.md)：显式受限调用可分别报告预算和提前结束；无效预算可以在发送前重试，读到超预算或不完整回复按测试范围收尾，重复关闭无害。保留旧 `call` 成功及既有报错语义，不延伸到原语直接抛出的所有 I/O 结果。
- Foshan 合批局部验收：构建模块策略 4 项，回环 RPC 源码 VM 和默认 Win64 PE 各 10 项，无失败或不支持；两项规范严格校验，无新增 Wang 残留。不执行被拒绝归档，不访问外部服务，未运行整仓、跨平台或 GitHub Actions。
- [ ] B1 多等待点仍在隔离树。需验证两个 PC 各自认证、同一 Task 可在不同站点观察、spill 与清理和真实冷归档；不改主线默认。

### Foshan 第八批局部交付

按 §0，能力域估算 79／71／57／69／0，即 **总进度 54.86%，Windows 核心 74.91%，其他四平台本轮正式验收 0%**。整体基础契约仍为 1/25；隔离 B1 不计为主线异步功能。

- [x] [语义查询采用已检查的枚举类型](openspec/changes/align-enum-symbol-type-identity/verification.md)：载荷枚举声明和签名引用采用同一类型键；保留符号身份、普通枚举和跨模块同名区分。
- [x] [秒表正确结算分段](openspec/changes/freeze-active-stopwatch-laps/verification.md)：新建/清零后读取为 0，停止时冻结未结算尾段，恢复时不把暂停纳入分段。不声称墙钟单调；旧停止态快照无法可靠恢复未结算尾段，迁移见文档。
- Foshan 合批局部：符号投影 3 项、实际 CLI JSON 对照、秒表 VM 和默认 Win64 PE 各 265 项全部通过；两个变更规范严格校验，自有进程无残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] B1 双等待实验已在隔离环境验证真实源码、冷归档和默认 Win64 PE；保持默认关闭与旧读取器拒绝，B2/B3 尚未验收。本批不推送实验代码。

### Foshan 第九批局部交付

按 §0，能力域估算 79／71／58／70／0，即 **总进度 55.21%，Windows 核心 74.91%，其他四平台本轮正式验收 0%**。完整基础契约仍为 1/25；隔离异步实验不计作主线能力。

- [x] [无工作区时保留显式目标](openspec/changes/preserve-no-workspace-command-target/verification.md)：check/build/test 带 --all 时不再把显式源文件或测试子目录换成包根。无工作区但希望覆盖整包，应显式传包目录；有工作区时继续按成员运行。
- [x] [带步幅的字节行复制](openspec/changes/copy-strided-byte-rows/verification.md)：纯 Wang API 在写入前验证两端完整范围；同缓冲重叠也遵循原始源数据，保持填充/其他字节不变，无整图临时分配。零尺寸与失败可重试，现支持非负步幅。
- 同一 Windows 合批：工作区 5 项，binary 源码 VM 与默认 Win64 PE 各 16 项，图集示例 VM/PE 输出一致，两项变更规范严格校验，无新增自有 Wang 残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] B2 在隔离树通过两份三等待点夹具的源码 VM、冷包和实际 Win64 PE，Win64 三个独立等待点为 4→3→2 个线程，关闭态和旧 ABI3 重检对照仍拒绝。实验仍默认关闭，未推送，不代表正式 P01 已验收。

### Foshan 第十批局部交付

按 §0，能力域估算 79／71／59／71／0，即 **总进度 55.56%，Windows 核心 74.91%，其他四平台本轮正式验收 0%**。完整基础契约仍为 1/25。只计主线交付，未将隔离异步计入。

- [x] [命名载荷匹配的局部重命名](openspec/changes/index-checked-named-match-bindings/verification.md)：在同一可检查的无导入文档内，声明、守卫和结果处都索引到各自分支的绑定；同名其他分支、构造器和弃元不误改。实际 CLI 的 UTF-16 位置对照通过，不声称跨模块。
- [x] [YAML 文档起始 BOM](openspec/changes/recognize-initial-yaml-bom/verification.md)：两个解析入口都识别绝对开头单个 BOM，键名不会含文档标记，重复键不再漏检；预算与后续位置原数据保留。
- 同一 Windows 局部组：编辑器 10 项和一次实际 CLI；YAML VM／Win64 PE 各 13 项，原订单消费者各 5 项；两项变更规范严格校验，无新增自有 Wang 残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] B3 八等待点/十二保存槽在隔离环境通过源码、冷包和 Win64 PE；第九站与第十三槽拒绝，默认和旧读取器仍拒绝实验包。未启用、未推送。
- [ ] P01 C1 的作用域交接仍在隔离开发。根 VM 错误后会等待现有任务；若某普通任务等待仅由错误后路径触发的解锁，可能无法退出。按根调用归属取消并排空的 Windows 验收未关闭；不以外部测试期限代替运行时清理。

### Foshan 第十一批局部交付

按 §0，能力域估算 79／72／60／71／0，即 **总进度 56.04%，Windows 核心 75.42%，其他四平台本轮正式验收 0%**。完整基础契约仍为 1/25；隔离异步和待实施设计不计进度。

- [x] [热重载保留只读集合的共享身份](openspec/changes/preserve-hot-readonly-collection-aliases/verification.md)：只读视图和底层可变容器在候选内仍共享一个存储对象，不改可写权限；原本独立的容器不合并，拒绝的候选不污染旧代。原来的实际 watch 行为 1/1 → 2/1，候选通过同一复现 1/1 → 2/2。
- [x] [确定性 RGBA8 PNG 导出](openspec/changes/encode-stored-rgba8-png/verification.md)：纯 Wang 模块，分配前核对像素区域、步幅与字节预算。未压缩存储块、固定顺序，无额外整帧副本；只导出，不处理解码、色彩转换或压缩优化。同名外部依赖键需要改名。
- Windows 合批局部：热迁移 4 项、登记 2 项、PNG VM 和 Win64 PE 各 6 项，实际图集示例二进制摘要一致。独立分车道还核对了冷包、CRC/Adler 和跨块边界。三项变更严格校验，自有 Wang 无残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] C1 作用域转交通道单次交付 100 轮各通过源码 VM、无松散源码的冷包和实际 Win64 PE；保留默认关闭与旧版拒绝，未推送实验代码。C2 另验先绑定再发送和真实取消令牌。
- [ ] [根任务失败时按归属排空](openspec/changes/quiesce-failed-root-invocations/tasks.md) 仅新增待实施方案；VM、可恢复原生测试、计时器和宿主的独立门禁尚未完成。

### Foshan 第十二批局部交付

按 §0，能力域估算 79／72／61／72／0，即 **总进度 56.39%，Windows 核心 75.42%，其他四平台正式验收 0%**。基础契约仍 1/25；不把隔离原型计入主线。

- [x] [二进制半精度交换](openspec/changes/exchange-binary16-fields/verification.md)：纯 Wang 提供 binary16 与 float32 的显式大小端转换，最近偶数舍入并处理次正规数、符号零、溢出和规范 NaN，写入失败不改动缓冲。独立参考覆盖 65,536 个编码和 1,116 个代表性舍入输入。
- [x] [避免归档依赖路径冲突](openspec/changes/avoid-archive-dependency-path-collisions/verification.md)：自动分配外部包目录时先保留本地目录。真实应用源运行和只有归档的冷运行都输出 42；原有 ABI 2 和重复键拒绝保留。
- 同一 Windows 候选通过归档 Rust 3 项、半精度 VM 和 Win64 原生各 8 项，实际半精度顶点包两端同字节；两项规范严格校验，无新增自有 Wang 进程残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] 根错误后普通 VM 子任务收尾仅在隔离原型通过五项定向测试；默认关闭。计时器、续体、宿主重入和原生恢复路径尚未签收。
- [ ] C2 作用域交接仍隔离。暂未通过源程序正例门禁，不能合入或宣称可用。

### Foshan 第十三批局部交付

按 §0，能力域估算 80／72／62／72／0，即 **总进度 56.86%，Windows 核心 75.91%，其他四平台正式验收 0%**。基础契约仍 1/25，不把隔离实验计入主线。

- [x] [模块权限按已解析的目标检查](openspec/changes/align-checked-builtin-admission/verification.md)：源码检查、VM 和冷包准入使用同一内建能力集合，不因同名用户函数误判；不改默认开放语义和 ABI 2。拒绝条件只验准入，不执行；明确允许的实际程序源码和冷包都输出 42。
- [x] [纯 Wang MINSTD 可回放流](openspec/changes/replay-minstd-streams/verification.md)：显式种子、跳步、有界拒绝采样，失败不提交状态。独立参考核对 512 种初始状态。仅用于可重现的非安全序列，不替代通用或安全随机。标量 step/advance 有效应证明；抽样接口不承诺零分配。
- 同一 Windows 候选：权限 31 项、内置包注册 2 项、回放库 VM 和 Win64 PE 各 6 项，实际回放示例两端输出一致；两项 OpenSpec 严格通过。自有 Wang 无残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] C2 的三种作用域模式在隔离树通过源码、冷包和 Win64 PE，保留关闭态和旧读者拒绝；未推送或启用，原 scope 完整迁移仍未完成。
- [ ] 普通 VM 根错误隔离原型追加计时器收尾：本机定向用例和实际 CLI 已通过，默认仍关闭；续体内部计时器、宿主重入、原生恢复路径等仍待验证。

### Foshan 第十四批局部交付

按 §0，能力域估算 80／72／63／73／0，即 **总进度 57.21%，Windows 核心 75.91%，其他四平台正式验收 0%**。基础契约仍 1/25，不计隔离原型。

- [x] [VM 重打包替换旧负载](openspec/changes/replace-vm-bundle-payload/verification.md)：剥离已识别的历史负载，再写入新的。实际直接打包与以旧成品为 runtime 重打均为 32,064,313 字节、SHA-256 相同，旧内容标记消失。损坏输入先拒绝，不替换原输出；未执行生成物。
- [x] [纯 Wang 整数 2D 命中](openspec/changes/classify-int32-hit-regions/verification.md)：在同一 SoA 表上支持全 int32 方向、闭线段相交和有限预算的多边形点选。边界优先，内部采用奇偶规则；独立参考 1,088 个判定一致。扫描不逐顶点分配，不承诺零分配。
- 同一 Windows 候选：重打包 11 项、注册 2 项、几何 VM 和 Win64 PE 各 7 项，实际地图示例两端分别输出内部、边界、缺口。两项 OpenSpec 严格通过、自有 Wang 无残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] C2b 的 Ready 路径一次性启动嵌套叶任务：实际源码 VM、无源码冷包及 Win64 PE 已通过，隔离且默认关闭；原 scope 的多观察者失败与祖先环未迁移。
- [ ] 根错误后旧续体及其内部计时器的归属原型本机定向测试已通过；未合入或启用默认，其他根入口和原生恢复路径仍未签收。

### Foshan 第十五批局部交付

按 §0，能力域估算 80／72／64／74／0，即 **总进度 57.56%，Windows 核心 75.91%，其他四平台正式验收 0%**。完整基础契约仍是 1/25，不含隔离实验。

- [x] [构建清单按已检查的源码模块计数](openspec/changes/count-checked-source-modules/verification.md)：三个实际项目准确记录 1／1／3，存在合法空锁文件不改变归档与清单字节。保留字段名与 ABI；不是监控文件数，也不是裁剪后代码段数。
- [x] [纯 Wang 的有界 PCM16 WAV](openspec/changes/exchange-bounded-pcm16-wave/verification.md)：可检查单/双声道小端 PCM16 的有效数据窗口，以及在字节预算内导出；不播放，不声称支持压缩或可扩展 Wave 格式。截取右声道示例在 VM 和真实 Win64 PE 均产生同一 48 字节，另经冷包和独立 Python 参考对照。
- 同一 Windows 候选通过清单 6 项、包注册 2 项、WAV VM 和 PE 各 8 项；两项规范严格通过，没有新增自有 Wang 残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] 根错误清理的顶层命名宿主入口 H1 仍默认关闭。原型定向通过，不等同 HTTP 独立请求域，也未合入产品。
- [ ] C2c 的两个观察句柄按序发布、叶错误聚合和独立兄弟收尾仍在隔离开发；不能宣称完整 scope 已迁移。

### Foshan 第十六批局部交付

按 §0，能力域估算 80／72／65／75／0，即 **总进度 57.91%，Windows 核心 75.91%，其他四平台正式验收 0%**。基础契约仍 1/25，不将隔离实验计作主线。

- [x] [多成员构建默认分别保存库](openspec/changes/isolate-implicit-workspace-libraries/verification.md)：同名包默认输出到各成员自己的 build 目录；目录冲突在钩子和写入之前拒绝。实际两份归档及清单各与显式目录输出逐字节一致，没有覆盖或运行生成物。
- [x] [纯 Wang CRC32 与 CRC32C 局部提速](openspec/changes/accelerate-checksum-windows/verification.md)：校验值、增量写入、合并和 PNG 字节保持不变。旧版相同编译器的 Foshan x64 PE 暖身交错对照中，两种 CRC 的中位耗时约从 51.5 ms 降至 31 ms，固定 PNG 用例从 61.3 ms 降至 38.9 ms；只代表这批本机输入和配置。
- 同一 Windows 局部组：工作区 7 项，checksum 与 PNG 的 VM 和 Win64 PE 各 6 项，实际图集产物保留历史字节摘要；两项 OpenSpec 严格通过，无新增自有 Wang 残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] C2c 双观察者、单一预期错误与独立兄弟收尾在隔离环境三条 Windows 路径已通过；实验仍关闭，C3 祖先环尚需联合验收。
- [ ] 同一 VM 的 H2 请求域仅在隔离原型通过合成测试；默认关闭，未开网络端口，未验证原生测试路径。

### Foshan 第十七批局部稳定版

按 §0，能力域估算 80／72／66／76／0，即 **总进度 58.26%，Windows 核心 75.91%，其他四平台正式验收 0%**。完整基础契约仍为 1/25；未把隔离原型计入主线。

- [x] [原生测试结果独立成行](openspec/changes/frame-native-test-result-lines/verification.md)：`Io.Print` 不换行也不吞测试结果。底层测试专用帧分隔输出和状态；CLI 成功核验后才移除分隔，保留用户空行并兼容原有裸状态行。合并候选解析 2 项、真实 Win64 集成 4 项通过，覆盖未换行输出和失败后继续。
- [x] [纯 Wang 定时器查询不分配快照](openspec/changes/avoid-timer-poll-snapshots/verification.md)：保留原有快照 API，空／非空队列尚未到期时直接读标量堆顶。配对原生探针的 16,384 次查询额外分配从 49,152 次、2,752,512 字节降至零。合并后用内置导入检查 heap、timer、房间和帧预算，VM 和自链接 Win64 各 15 项通过；实际房间样例输出与 README 字节一致。
- 同一 Windows 候选 `b7f49e1`：局部规范严格通过；私有作业退出，无新增 Wang 进程残留。不含整仓、跨平台、GitHub Actions 或发行。
- [ ] C3 真实非祖先 Ready 后同步观察直接祖先，实际源码、冷包和 Win64 输出 `ancestor join delivered false`；类型化循环等待在安装／登记前拒绝。隔离开关仍关闭；完整 scope 组合与 D1 尚未签收。
- [ ] Win64 原生失败恢复 N1 的私有 C 探针已退出并回收票据，但实际生成的 Wang 测试入口、链接子任务和 Arc 尚未验收。

### Foshan 第十八批局部稳定版

按 §0，能力域估算 80／73／67／77／0，即 **总进度 58.84%，Windows 核心 76.42%，其他四平台正式验收 0%**。完整基础契约仍为 1/25；未把隔离原型计入主线。

- [x] [热更新句柄载荷预检](openspec/changes/validate-hot-handle-payload-types/tasks.md)：已进入复用路径的 Rc／Arc／Weak 只复用同一受检载荷类型。发现已检查类型变化时，在初始化和切代前拒绝，继续沿用旧句柄及旧路由。Foshan 两个定向用例加一个既有活 Arc 控制；没有执行不兼容候选。不声明已解决跨代同名名义布局或 Arena／ArenaRef 状态。
- [x] [纯 Wang 二进制分块拷贝](openspec/changes/move-unaligned-buffer-blocks/verification.md)：保留全部范围先验证、非对齐与重叠方向，完整 16 字节一组。Foshan 等输入配对原生：24 次 256 KiB 非对齐拷贝中位约 52.1→1.2 ms，实际 WAV 探针约 54.7→2.3 ms；不是小块优化，15 字节原生探针约慢 6.9%，样本区间重叠，探针 PE 增 1,024 字节。
- 同一 Windows 候选 `c70083d` 以内置导入跑 binary 19 项、WAV 8 项，VM 和自链接 Win64 各通过。PNG／语音切片／库存帧三个示例的新 VM 与 PE 字节与旧 VM 一致；相关规范严格通过，私有作业无残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] 异步 D1 两个原始分支夹具完成隔离迁移验收（进度 13/29 只计隔离）：条件／臂失败不汇合，真假臂实际 Win64 线程各为 5→4→3；源码、冷包、同源关闭控制通过。D2 作用域竞态、完整 scope 仍待验，未开启默认。
- [ ] 原生 N2a 实际生成测试入口的六项失败、恢复与截止场景在私有 Win64 通过；关联父子、Arc 及计时器不在该收据，未发布。

### Foshan 第十九批局部稳定版

按 §0，能力域估算 80／73／68／78／0，即 **总进度 59.19%，Windows 核心 76.42%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [纯 Wang cron 周日及步长边界](openspec/changes/expand-weekday-sunday-alias/verification.md)：显式星期字段支持 `7` 作为周日，`0` 与 `SUN` 同值去重；区间和步长先按原值展开，通配域不扩大，超大步长不过界。旧版 Foshan VM 和 Win64 都拒绝 `7`，新内置导入的 VM 与自链接 Win64 各通过 9 项。
- [x] 日历示例实际源码、无松散源的冷包和自链接 Win64 输出字节一致；独立公历参考 600 个结果一致。未跑整仓、跨平台或 GitHub Actions。
- [ ] 完整作用域 C4 已在隔离 Windows 的源码、冷包及 PE 核对原输出；另外用同一 fixture 的真实叶任务队列项验证 VM 主函数确实在叶仍挂起时返回，后来收尾为零。该独立证据不等于在 PE 中直接测出返回瞬间，或已发布实验能力。当前异步 14/29 仅指逐份隔离验证，D2 和合并验收仍未完成。

### Foshan 第二十批局部稳定版

按 §0，能力域估算 80／73／69／79／0，即 **总进度 59.54%，Windows 核心 76.42%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [终端标签文字与填充宽度](openspec/changes/measure-cli-control-labels/verification.md)：`cli.strip_ansi` 识别本库生成的完整光标、样式和 OSC 8 链接标记，不吞标签文字或把链接地址当文字。未知或不完整序列保留；不是安全净化器，也不是东亚终端列宽计算。填充只算一次差值，并拒绝无法表示的长度。
- [x] 内置 CLI 标准库的 Windows VM／原生各 14 项通过；原例源码、无松散源冷包、自链接 PE 输出字节一致。精确候选 `bd9a5ce`，仅跑局部验证，未跑整仓、其他平台或 GitHub Actions。
- [ ] C4 和 D2 的两份独立入口已在同一隔离二进制中通过 VM、冷包与 Win64；两包字节与分别验收时相同。D3 多重选择还在联合验收；试验保持默认关闭。

### Foshan 第二十一批局部稳定版

按 §0，能力域估算 81／73／70／80／0，即 **总进度 60.11%，Windows 核心 76.91%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [普通库构建失败保留上一份归档](openspec/changes/publish-library-report-before-archive/verification.md)：先锁定并写好必需报告，最后发布归档。Foshan 的 `build-lib` 与 `build --mode lib` 都实测报告被占用时返回错误、旧归档与报告均不变、不报成功；释放锁后重试成功。保留首错、清暂存，旧／新报告均限 16 MiB。不承诺断电或并发读取下双文件快照原子性。
- [x] [检查器保留局部 Arena 别名的同一生命周期](openspec/changes/track-direct-local-arena-aliases/tasks.md)：直接绑定 `Arena` 或 `ArenaRef` 的同型局部标识符后，原帧结束仍可被检查器识别。定向 Rust 组 7 项；健康别名在源码 VM 与冷包通过，既有正常无别名 Win64 PE 通过。Win64 对健康别名仍给出明确不支持诊断，不是原生功能落地。
- 同一 Windows 候选 `0b54009`：普通归档回滚／锁／上限定向 Rust 共 5 项，两条真实入口各做成功、失败、重试，不执行这些验证归档。相关规范严格通过，无新增残留进程。未运行整仓、其他平台或 GitHub Actions。
- [ ] 双重选择 D3 两个原 fixture 已通过源码、冷包、Win64 隔离，两个原生门控出口均按 5→4→3→2 个线程退出。仅隔离验收 17/29，不等于默认功能。

### Foshan 第二十二批局部稳定版

按 §0，能力域估算 81／73／71／81／0，即 **总进度 60.46%，Windows 核心 76.91%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [纯 Wang 配置保留非 ASCII 空白](openspec/changes/preserve-config-scalar-spaces/verification.md)：`yamlconfig` 只把 ASCII 空格和 Tab 当作此处的格式分隔，保留键和值内的 Unicode 字面字符。带此类空白的普通文本不会再被误判为布尔或数字。依赖旧版自动裁边的配置需显式移除不想保留的字符。
- [x] 同一 Windows 候选 `c627a23` 的配置和订单用例在 VM／Win64 各通过 17＋5 项。健康示例的 VM、冷包和自链接 PE 输出字节一致。两个规范严格通过；关闭的沙箱路径没有放宽，未运行整仓、其他平台或 GitHub Actions。
- [ ] D4 嵌套选择隔离构建和定向验收进行中；尚未开启默认能力。

### Foshan 第二十三批局部稳定版

按 §0，能力域估算 81／74／72／82／0，即 **总进度 61.04%，Windows 核心 77.42%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [Win64 普通任务使用统一受检调用计划](openspec/changes/unify-win64-task-invocation-ownership/tasks.md)：静态确认目标、参数顺序和现有 Arc 使用方式；合法但尚无法精确刻画的宽度转换保留原有发射路径。Windows 计划检查 3 项，三个 VM／默认 Win64 原生兼容用例通过；本轮没有改变默认 ABI、运行时或释放行为，不算完成交接协议。
- [x] [ISO 日期解析拒绝无效输入](openspec/changes/validate-iso-calendar-fields/verification.md)：非法日期、时分秒、偏移和尾随文本不再悄悄变成另一个时间；合法格式和毫秒截断保持。Windows 默认候选内置日期用例 VM／PE 各 10 项，使用样例各 1 项；288 个独立参考结果一致，原示例 VM、冷包和原生字节相同。
- 同一 Windows 候选 `e920693`，范围内规范严格通过、未新增残留进程。未运行整仓、其他平台或 GitHub Actions。
- [ ] 嵌套选择 D4 已通过三种 Windows 隔离入口；待验有界循环。统一任务所有权的运行时交接、调用域、计时器、续体及默认切换仍未完成。

### Foshan 第二十四批局部稳定版

按 §0，能力域估算 81／75／73／83／0，即 **总进度 61.62%，Windows 核心 77.93%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [源码监视按实际读到的版本判断重试](openspec/changes/bind-source-watch-to-consumed-inputs/tasks.md)：编译失败时不会把未用于本次编译的预扫描版本错误记为“已处理”；本地已授权依赖清单也按加载器实际读到的字节记录。Windows 定向 10 项（新增 4 项及现有 6 项控制）。这轮不重新加载根 Project 清单，不扩大依赖授权。
- [x] [分帧读写支持固定缓冲的显式窗口](openspec/changes/bound-framing-input-windows/verification.md)：只消费指定来源段，非法窗口不污染新接口状态；原地编码先移动载荷再写短头，保留旧接口行为，不声称零拷贝。462 组独立快照对照；同一 Windows 候选 VM 与自链接 PE 各 14 项，库存示例 VM、冷包、PE 输出字节一致。
- 同一候选 `7025125`，局部规范严格通过；有界作业无新增残留。未运行整仓、其他平台或 GitHub Actions。
- [ ] D5a 有界计数和守卫提前退出已在源码、冷包及原生隔离通过（21/29 逐份夹具）；只读根状态为此证据边界。D5b 可写累加器和正式默认能力仍待验。

### Foshan 第二十五批局部稳定版

按 §0，能力域估算 81／76／74／84／0，即 **总进度 62.20%，Windows 核心 78.44%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [根清单热更新用发现时的实际字节](openspec/changes/capture-root-manifest-during-source-discovery/tasks.md)：编辑器快速二次保存不会再让监听错把没有编译的版本标成已处理。目录项目按有效入口重新发现；显式文件入口固定；失败保留旧程序，清单、依赖或插件的权限没有放宽。Windows 来源监视定向 16 项，其中 6 项为根清单对照。
- [x] [纯 Wang 带洞及多轮廓点选](openspec/changes/classify-compound-hit-regions/verification.md)：`hit2d.locate_rings` 按每个环分别闭合、奇偶规则和边界优先分类，不在轮廓之间造边。保留原 `locate`，不承诺多边形拓扑并集。独立整数参考 3,253 点一致；同一 Windows 候选 VM／PE 各 12 项，原示例源码、冷包与原生输出一致。
- 精确候选 `4544dd0`，局部规范严格通过，无新增残留。未运行整仓、其他平台或 GitHub Actions。
- [ ] D5b 唯一写回位置的计数、取消和除零回滚已通过源码、冷包和 Win64 隔离验收（23/29）；交替目标、默认异步及正式任务所有权交接尚待验。

### Foshan 第二十六批局部稳定版

按 §0，能力域估算 81／77／75／85／0，即 **总进度 62.78%，Windows 核心 78.96%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [C 宿主同时读取的字符串保持有效](openspec/changes/preserve-simultaneous-embed-strings/tasks.md)：迭代返回的字符串键和值不互相覆盖；回调接收多个字符串时，所有参数在该次调用期间保持有效，返回值在借用结束前复制。保持原 C ABI；Windows Rust 公共接口用例 3 项并用 MSVC 编译独立 C 宿主，实际 DLL 输出 `embed string lifetime: ok`。不声明旧无效引用可安全读取。
- [x] [纯 Wang UTF-8 ↔ UTF-16LE/BE 严格转码](openspec/changes/transcode-utf16-byte-fields/verification.md)：显式端序与字节窗口，完整检查和预算预检在输出分配前完成；保留 NUL 与 BOM，拒绝无效编码并报告字节偏移。不改旧 API 或指针接口。Windows VM／Win64 各 10 项，独立对照覆盖 22 组有效字段和 38 个拒绝方向，原示例源码、冷包和原生字节相同。
- 默认 CLI 候选 `c319b9a`，独立健康 C 宿主使用相同 FFI 源 `224a262` 的 DLL；相关规范严格通过。未运行整仓、其他平台、GitHub Actions。
- [ ] D5c1 交替等待仍在联合验证。W2 每次调用的私有所有权包通过 11 个真实 Win64 场景，但尚未默认启用；W3 每例域、定时器和续体仍未合并。

### Foshan 第二十七批局部稳定版

按 §0，能力域估算 82／77／76／86／0，即 **总进度 63.35%，Windows 核心 79.44%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [C 宿主先检查标量参数再调用](openspec/changes/validate-embed-scalar-calls/tasks.md)：按已检查签名验证实参数量、标量类别及范围，`float32` 按单精度落位。错配在运行用户函数或回调前返回错误，保留现有输出和句柄。Windows Rust 用例 4 项，同源 DLL 对独立 MSVC C 宿主通过；ABI 版本未变，依赖旧错参宽容的调用方需按签名传参。
- [x] [SoA 按行索引做稳定排序](openspec/changes/order-soa-row-indices/verification.md)：只写调用者指定目标列的有效窗口，不挪动实体其他数据；平键无论升序或降序都按原行号。Windows VM 与 PE 各 11 项；128 个独立参考表、1,512 个索引吻合，原粒子示例源码、冷包和原生字节一致。不承诺帧时间或零分配。
- 默认 CLI 候选 `d9855ba`，独立 C 宿主来自同一修复 `7bca836` 的实际 DLL。相关规范严格通过，未跑整仓、其他平台或 GitHub Actions。
- [ ] D5c1 独立交替等待已通过三个 Windows 入口。兼有父任务继承的固定调度仍需单独验收；私有试验未默认开启。

### Foshan 第二十八批局部稳定版

按 §0，能力域估算 82／78／76／87／0，即 **总进度 63.68%，Windows 核心 79.96%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [C 宿主可只读预检记录模式](openspec/changes/preflight-embed-record-readers/tasks.md)：在导入前比较已加载写者和读者的受检声明，报告新读者所需的缺失字段；适用于同一或两个存活引擎，不改已有演进、导入或权限行为，不验证任意存档二进制，也不自动迁移。Windows Rust 4 项及匹配 DLL 的独立 C 宿主通过。
- [x] [粒子回放逐帧核对完整位置与速度](openspec/changes/verify-particle-replay-state/verification.md)：每轮 10,000 帧检查 320,000 个状态值，原输出不变。原加权和漏掉的相互抵消位移与末帧速度偏差，在私有 VM／Win64 对照中都能定位到第一处。默认／相位 2 与独立参考逐字节一致，根进程再验证相位 2 的源码、冷包与真 Win64 PE。
- 候选 `5c3e0fe`，同源存档预检 DLL `fc8a87d`，相关规范严格通过。未跑整仓、其他平台或 GitHub Actions，不能以粒子样例替代全语言确定性。
- [ ] 具有父任务的固定调度等待已通过源码、冷包与 Win64 隔离验证，共 25/29 旧夹具逐份验过。外置及局部计时器迁移、默认异步和发布门仍待完成。

### Foshan 第二十九批局部稳定版

按 §0，能力域估算 82／78.5／76.5／87／0，即 **总进度 63.92%，Windows 核心 80.21%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。运行时和 Wang 库各上调 0.5 个百分点，未给其他平台或正式发行门禁计分。

- [x] [热更时新增普通枚举字段](openspec/changes/initialize-hot-enum-members/verification.md)：未标记 class 可用 `@default(member = "Ready")` 选定字段所属枚举的成员。旧实例保留别名和已生效的值；改名、重编码或换归属不能用默认值绕过。Windows VM 定向 3 项，覆盖 5 次成功切换与 14 次拒绝后继续使用旧程序。不改变存档或标记类型的规则。
- [x] [纯 Wang 随机流回退与重放](openspec/changes/rewind-minstd-streams/verification.md)：`minstd.rewind` 按实际消耗的原始步数回退，不是撤销游戏事件。普通 `import minstd;` 在集成 CLI 下通过 VM／原生各 10 项；示例和独立 1,024 行参考在源码 VM、隔离冷包和真 Win64 PE 下分别逐字节一致。
- 集成源码 `f670e8f`，枚举用例在同源 VM `1928cdb` 上验证，未重复跑。两项变更及对应规范严格验证；13 个集成作业正常退出且无活动子进程。未跑整仓、其他平台或 GitHub Actions。
- [ ] 带载荷枚举迁移、用户自定义迁移钩子、在途异步帧和旧代回收仍需独立证明；本批不改变默认异步状态。

### Foshan 第三十批局部稳定版

按 §0，能力域估算 82／78.5／77.1／87／0，即 **总进度 64.07%，Windows 核心 80.21%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅库与工具域上调 0.6 个百分点，加权后增加 0.15 个百分点。

- [x] [格式化不改变插值中跨行字符串的值](openspec/changes/preserve-interpolated-literal-spans/verification.md)：用词法器的原始字节范围保护嵌套普通串、原始串与字节串，闭合后的代码仍参与缩进。格式矩阵 280/280；原先将空格移到下一行的合法样本在两次格式化前后输出逐字节不变，`--check` 从 1 变为 0，坏串拒绝写入。
- [x] [纯 Wang 增量 UTF-8 解码与 CSV 联用](openspec/changes/decode-strict-utf8-windows/verification.md)：`utf8.decoder()` 可从原始字节窗口拼完跨块字符，非法或末尾截断时保留首错位置。内置模块普通导入 VM／原生各 8 项；219 个切分结果在源码 VM、隔离冷包和真 Win64 PE 上与独立参考逐字节一致。
- 集成源码 `a654bbe`，两项变更及对应规范严格通过。17 个集成作业按预期退出，无活动子进程。未跑整仓、其他平台或 GitHub Actions。
- [ ] 编辑器实际插件联调、文件流端到端输入与内存上界另行验收。本批没有改默认异步状态或关闭平台门禁。

### Foshan 第三十一批局部稳定版

按 §0，能力域估算 82／79.1／77.1／87／0，即 **总进度 64.21%，Windows 核心 80.52%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅 Windows 运行时上调 0.6 个百分点，加权增加 0.138 个百分点；既有接口、测试和构建检查不重复计分。

- [x] [Windows 原生文本与原始字节分流](openspec/changes/verify-text-byte-ingress/verification.md)：整文件读文本拒绝非法 UTF-8，分块读按每次读取独立替换，读原始字节不改值。十六进制两种解码入口不再静默跳过坏数据，解码到文本和返回原始字节遵守各自规则。实际 `wang test` 的 VM／原生各 5 项通过；源码、独立冷包、真 Win64 PE 输出逐字节一致。同一 PE 和新冷包分别正确拒绝 15 个异常编码。
- [x] **Windows x64 更新时先重建运行时。** `wang_hex_decode` 已从 FS 移到 types。拉取后先执行 `pwsh -NoProfile -File scripts/build-aot-runtime.ps1`，成功后再构建 CLI 与目标 PE。构建前检查用链接器的同一选择规则；六组隔离回放验证标准对象优先、缺伴件警告、混配及错误对象拒绝。只覆盖本次符号归属与对象格式，不保证同 ABI 的所有旧缓存都能被发现。
- 集成源码 `a2ed03c`，一项变更及三份规范严格通过。46 个集成作业按预期退出，无活动子进程。未跑整仓、其他平台或 GitHub Actions。
- [ ] OS 路径与参数编码、原始 ByteBuf 打开或读取失败、资源耗尽仍需单独验收。没有关闭整个字符串契约，也没有切换默认异步。

### Foshan 第三十二批局部稳定版

按 §0，能力域估算 82／79.1／77.1／87.5／0，即 **总进度 64.26%，Windows 核心 80.52%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅 Windows 可复现门禁与交付流程上调 0.5 个百分点，加权增加 0.05 个百分点。

- [x] [Windows x64 原生测试按文件监管进程树](openspec/changes/own-win64-native-test-processes/verification.md)：`wang test --native` 默认在创建时分配独立 Job，不设执行时限。可选 `--native-timeout-ms 1500` 只给每个已构建的测试 PE 计时，不包含排队、编译或项目钩子。超时只回收本文件的 Job，保留原始首错，文件报错而不把部分输出计作已通过或失败的用例；其余文件继续。
- 集成源码 `66d9cf0`，沿用第三十一批同源四枚对象。两项真实 CLI 验证通过：无时限正常执行并核对双路输出；显式超时回收已确认运行的子进程，独立同名进程和健康测试文件正常结束。外层限时保护未触发，活动进程归零。未重复计算隔离回归；未跑整仓、其他平台或 GitHub Actions。
- [ ] 逐用例可信回执、进程内任务所有权与内存收尾仍需独立验证。本批不接管未归属的用户程序，不改变默认异步。

### Foshan 第三十三批局部稳定版

按 §0，能力域估算 82／79.9／77.1／87.8／0，即 **总进度 64.47%，Windows 核心 80.93%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。运行时上调 0.8 个百分点，Windows 构建门禁上调 0.3 个百分点，加权增加 0.214 个百分点。

- [x] [Windows 进程参数与当前目录显示](openspec/changes/fix-win64-process-text-ingress/verification.md)：同一夹具以源码、移走源码后的 ABI 2 包及真实 Win64 PE 验证 Unicode、空参数、引号和跨旧截断边界的长参数。只有已确认导入宽字符接口的新 PE 执行四个非法 UTF-16 拒绝对照。没有改变文件系统授权。
- [x] **Arena 结束时释放槽数组。** [VM](openspec/changes/release-ended-vm-arena-storage/verification.md) 实际分配 100,000 个槽，有别名留存时容量仍从 131,072 降到 0；[Win64 独立探针](openspec/changes/return-win64-arena-slots/verification.md) 统计槽数组成功分配和归还均为 1,029 次，256 轮后存活 0。真实整数夹具的源码、隔离冷包与 Win64 PE 输出一致。这不是 RSS 或整个堆的回收证明。
- [x] [生成的 Windows types 对象与本地输入绑定](openspec/changes/bind-win64-types-inputs/verification.md)。已有同版 FS、sync、log 时执行 `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly`，再编译 CLI 和目标程序。缺少其他对象或切回旧协议时按对应版本完整重建。只校验这一条生成链的源码标识，不保证工具链或其他缓存的新旧。
- 集成源码 `1d1b212`。三组定向测试 6＋1＋7 项、单独 VM 容量用例、三例冒烟及四项变更与三份规范通过。19 个集成作业和 7 个规范作业均按预期退出。未跑整仓、其他平台或 GitHub Actions。
- [ ] 目录变更竞态、特殊路径、OS 其他文字接口、跨任务与复杂引用的生命周期、长稳内存和其余平台分别验收。本批不改变默认异步。

### Foshan 第三十四批局部稳定版

按 §0，能力域估算 82／80.4／77.1／87.8／0，即 **总进度 64.59%，Windows 核心 81.18%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.5 个百分点，加权增加 0.115 个百分点。

- [x] [C04：保留式热更的文件与进程操作](openspec/changes/gate-staged-hot-file-effects/verification.md)。已有程序时，候选初始化实际触达受限操作即拒绝，不再让它先改变文件或进入共享文件注册表。旧程序、热值和模块策略继续有效。把这些操作移到提交后的入口；首装和显式冷装载不变。[具体范围与例外](docs/hot-reload.md)。
- 源码 `fcf66e9`。VM 源码安全点及宿主对照 5 项，Rust 链接的公开嵌入 C ABI 归档测试 1 项，静态分类 1 项。首轮包装器清退异常及两份原测试程序的直接验收分别记录，未重复编译该组。
- [ ] 本批未跑独立 DLL、实际 CLI 文件监听或跨平台回归，不代表整个文件系统、进程或外部 I/O 可回滚。其余外部副作用和在途资源仍需逐域验证。

### Foshan 第三十五批局部稳定版

按 §0，能力域估算 82／80.8／77.1／87.8／0，即 **总进度 64.68%，Windows 核心 81.39%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.4 个百分点，加权增加 0.092 个百分点。

- [x] [C03：官方 C# 包装器的 ABI 准入与回调生命周期](openspec/changes/guard-managed-embed-callbacks/verification.md)。创建前核对 ABI v1；每个引擎按原名保留当前委托，替换成功后才释放旧引用。诊断注销与引擎关闭不再让包装器长期保留已退役的目标。宿主仍须单线程串行访问同一实例，禁止重入或通过裸句柄抢改绑定。
- 源码 `2ebe6ae`。Windows x64 实际 DLL 双引擎、64 次同名替换、5 次整数回调、2 次诊断及清空后静默均通过。确认 67 个已注册函数目标、3 个诊断目标在退役后回收；另 4 个未注册的无效名目标未被持有。不兼容版本对照拒绝且初始化计数为 0。两项规范校验严格通过。
- [ ] 未关闭 C03。失败注册的状态切换仅验证托管分支，未验证动态库卸载、Unity/IL2CPP、其他运行时或平台；未跑整仓或 GitHub Actions。

### Foshan 第三十六批局部稳定版

按 §0，能力域估算 82／80.8／77.6／87.8／0，即 **总进度 64.80%，Windows 核心 81.39%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅库与工具领域上调 0.5 个百分点，加权增加 0.125 个百分点。

- [x] [F04：单个直接 Git 依赖的显式更新与离线复用](openspec/changes/refresh-exact-git-dependency-ref/verification.md)。`wang get --update` 从来源精确选分支、标签或远端默认 HEAD，检出后核对提交。热、冷缓存更新同一分支生成相同锁；普通 `wang get` 可离线保留已安装的固定提交。同名已锁标签改指、分支缺失和非法引用均拒绝，旧锁逐字节不变。要改用新标签，先修改清单再显式更新。
- 源码 `859cf40`。Windows x64 自有本地 Git 源，14 次成功解析各有实际 Wang 消费者验证，另 4 次预期拒绝。单项 Cargo 测试通过，但首次外层 Job 未自然清空，已仅清退该 Job；同一测试程序直接隔离复验通过，自然归零。两项规范校验严格通过。
- [ ] 未关闭 F04 或整个包与模块契约。未验证并发缓存、传递依赖锁事务、断电写入、远端认证或其他平台；未跑整仓或 GitHub Actions。

### Foshan 第三十七批局部稳定版

按 §0，能力域估算 82／81.2／77.6／87.8／0，即 **总进度 64.90%，Windows 核心 81.59%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.4 个百分点，加权增加 0.092 个百分点。

- [x] [C01：原生字符串标量读取后的临时值回收](openspec/changes/release-scalar-text-temporaries/verification.md)。六种比较及 `Len/Contains/StartsWith/EndsWith/IndexOf` 只在读完后回收已确认归当前语句所有的直接文本、插值或非原地拼接结果，不追溯变量、参数、字段、视图或函数返回。
- 源码 `f6fae6e`。Windows x64 源码 VM 与同一真实 PE 在 1,024／2,048 轮的校验和、短路计数和五行 UTF-8 原值一致。原生分配／归还事件从 90,135／90,115 增至 180,247／180,227，净余额均为 20。五个内部 Job 均正常退出；Cargo 根退出后仍有一个未确认成员，仅清退该外层 Job 并核实归零。两项规范校验严格通过。
- [ ] 未关闭 C01。只验证逻辑事件，不推断 RSS、物理内存上界或全路径无泄漏。其他临时值、逃逸与异常路径仍需单独验证；未跑整仓、跨平台或 GitHub Actions。

### Foshan 第三十八批局部稳定版

按 §0，能力域估算 82／81.65／77.6／87.8／0，即 **总进度 65.00%，Windows 核心 81.82%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.45 个百分点，加权增加 0.1035 个百分点。

- [x] [E04：Windows x64 顺序文件句柄的生命周期](openspec/changes/retire-win64-file-handles/verification.md)。关闭旧别名不再影响复用槽位的新流，流和锁分别释放；读写方向不符（含空写）返回 `InvalidPath`。64 槽占满时，新的打开请求在创建或截断文件前拒绝。
- 源码 `a829a97`。VM 和同一自链接 PE 对照双游标、写入、追加及 130 次打开关闭；PE 单独核对 63 个读流加 1 个锁占满、原文件保留和打开失败后复用。Cargo 1/1，四个内部 Job 无异常。两次外层构建均退出 0，但各有一个 MSVC `vctip` 未自然退出，分别仅清退自有 Job 并核实归零。两项规范校验严格通过。
- [ ] 未关闭 E04。标识耗尽仅做静态边界审查；满槽拒绝不表示所有 I/O 失败均可回滚。未实现并发访问或系统级锁，未跑其他平台、整仓或 GitHub Actions。

### Foshan 第三十九批局部稳定版

按 §0，能力域估算 82／82.15／77.6／87.8／0，即 **总进度 65.11%，Windows 核心 82.08%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.5 个百分点，加权增加 0.115 个百分点。

- [x] [P0 schema：WNGR1 相邻版本新增必填字段的显式补值](openspec/changes/migrate-adjacent-portable-records/verification.md)。宿主对每一跳分别提交准确的旧记录和完整目标模板。稳定 ID 保留旧值，只从模板取新增值；删除必须有合法墓碑。没有新增字段时沿用严格读取，不放宽原有导入和预检。
- 源码 `ffdeb8a`。Windows x64 实际 DLL 只构建一次，独立 C 宿主一次运行核对 1→2、2→3 的固定字节、UTF-8 和内嵌零、短缓冲、合成超限、错误版本、活句柄与原全局。首轮 C 编译误将导入库当作源码，移到 `/link` 后重编宿主通过。三个构建 Job 各清退一个未确认附属；宿主自然退出，全部 Job 归零。两项规范严格通过。
- [ ] 未关闭 P0 schema。没有自动跨版本迁移、用户脚本、文件写入或持久化保证；仍要求可信宿主提供有效指针和独占、空闲的活引擎。未跑其他平台、整仓或 GitHub Actions。

### Foshan 第四十批局部稳定版

按 §0，能力域估算 82／82.30／77.6／87.8／0，即 **总进度 65.15%，Windows 核心 82.15%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.15 个百分点，加权增加 0.0345 个百分点。

- [x] [P0 numbers：标量 float64 极值](openspec/changes/align-binary64-extrema/verification.md)。`Math.Min/Max` 遇单个 NaN 时不论参数顺序都保留另一数；混合零取最小值 -0、最大值 +0。两 NaN 沿用公开的规范位模式。VM、独立冷目录的 ABI 2 归档和自链接 Win64 PE 各核对 256 对输入和 2 组折叠，516 行均与独立整数参考相符。
- 实测源码 `930b34f` 基于 `49e770b`。Cargo 1/1，五个内部 Job 正常；两个外层构建各清退一个自有 MSVC `vctip` 并核实归零。缩短过长的需求段落后，两项严格规范通过。集成到 `4847aef` 时，`c92c287` 的 12 个变更文件与实测源码逐项相同，`81f0f13` 复用原证据与规范修订，六项运行时输入标记未变；未把合并后的整树当成已重新构建。
- [ ] 未关闭 P0 numbers。不承诺 NaN 原始载荷或符号。未验证其它原生平台、自定义浮点环境、SIMD、FMA、整仓或 GitHub Actions。

### Foshan 第四十一批局部稳定版

按 §0，能力域估算 82／82.48／77.6／87.8／0，即 **总进度 65.19%，Windows 核心 82.25%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.18 个百分点，加权增加 0.0414 个百分点。

- [x] [P0 reload／C04：热更迁移首错定位](openspec/changes/locate-first-hot-global-conflict/verification.md)。多个保留值冲突时，按候选工程已检查的冷初始化顺序选择首错，不以哈希遍历或 import 的文本顺序代替。诊断指向候选文件和声明范围，安全点摘要只附位置；显式 schema 预检仍优先。
- 实测源码 `371c8c1`。Windows VM 直接装载、内存安全点、预检和实际链接的 C 导出回调共 4/4 通过。拒绝后旧状态和授权仍有效，兼容候选可以提交。首轮 1/4，纠正测试对独立依赖顺序及归档路径的预期后通过，生产源码未变。两轮 Cargo 各清退一个未确认的自有 Job 附属并核实归零；两项严格规范通过。
- [ ] 未关闭 P0 reload 或 C04。未测独立 DLL、实际文件监听、原生代码换装、旧代回收或长期并发；未跑整仓、其他平台或 GitHub Actions。

### Foshan 第四十二、四十三批联合局部稳定版

按 §0，能力域估算 82／82.74／77.78／87.8／0，即 **总进度 65.30%，Windows 核心 82.38%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。运行时增加 0.26 个百分点，标准库与工具增加 0.18 个百分点，加权增加 0.1048 个百分点。

- [x] [W42：Win64 字符串标准错误输出](openspec/changes/lower-win64-text-stderr/verification.md)。`Io.Eprintln(string)` 对参数求值一次。源码 VM、冷归档 VM 和默认自链接 PE 的 stdout 各 29 字节、应用 stderr 各 56 字节，逐字节相符。空行、内嵌 NUL、中文、补充字符和末尾已有 LF 均按预期保留，程序继续执行；只有冷归档的安装通知单独核对。
- [x] [W43：UUID v4／v7](openspec/changes/align-win64-uuid/verification.md)。三路分别生成 64 对，检查格式、版本、变体和 v7 大端 Unix 毫秒时间窗。各路 128 条标识在样本内无重复，去掉时间后各有 64 个不同 v7 尾部。不要求三路随机字节相同。
- 联合源码 `33f11bb`，含实测 FS 对象的候选 `b86638a`。一次离线 Cargo 精确运行 2/2 通过，十个内部 Job 无异常；运行时构建和 Cargo 各有一个未确认的附属进程，仅清退各自的外层 Job 并核实归零。两项变更及两项规范严格校验通过。
- [ ] 未关闭 P0 strings／runtime。W42 的单独 AOT 导入与拒绝测试本轮未跑；未注入写入或随机源故障，不承诺跨流顺序、UUID 绝对唯一或严格递增。未验 hosted、原生测试宿主、整仓、其他平台或 GitHub Actions。

### Foshan 第四十四、四十五批联合局部稳定版

按 §0，能力域估算 82／82.96／78.20／87.8／0，即 **总进度 65.45%，Windows 核心 82.49%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。运行时增加 0.22 个百分点，标准库与工具增加 0.42 个百分点，加权增加 0.1556 个百分点。

- [x] [W44：普通同步调用的整数 Rc／Arc 临时参数](openspec/changes/check-direct-strong-temporaries/verification.md)。已证明不留存引用的直调和扩展调用按求值顺序登记新建与 Clone 的所有权，借用参数不释放。定向测试 9/9；同一 Win64 PE 从 32 增至 64 轮，新增分配、释放各 128 次。可恢复退出按生成的 IR 核对，不把增量等额当成全程序零泄漏或 RSS 结论。
- [x] [W45：Wang SoA 有序行索引查询](openspec/changes/query-ordered-soa-rows/verification.md)。支持整窗校验、同键上下界和闭区间对应的半开槽范围。VM 和原生各 16/16；原示例 27 字节、独立线性参考 336 行 5,305 字节，源码 VM、隔离冷包 VM 和默认自链接 PE 分别逐字节相符。快速查询只检查探测到的行号，键或索引可能变化时必须重新排序或先做整窗校验。
- 合并源码 `dc1231a`。W44 初编因测试助手的 Arc 类型不匹配而中止，尚未跑用例；仅修测试后通过。两个 Cargo Job 均已归零，第二个只清退本 Job 内一个未确认的附属进程。W45 的 14 个 Job 全部自然归零。两项变更及 SoA 规范严格校验通过。
- [ ] 未关闭 P0 memory、IR 或 containers。普通任务相邻对照未跑，未证明任意调用、跨线程寿命、性能或零分配；未跑整仓、其他平台或 GitHub Actions。

### Foshan 第四十六批局部稳定版

按 §0，能力域估算 82.24／82.96／78.60／87.8／0，即 **总进度 65.60%，Windows 核心 82.61%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。语言语义增加 0.24 个百分点，标准库与工具增加 0.40 个百分点，加权增加 0.1528 个百分点。

- [x] [P0 modules／F04：传递依赖的锁与检出一致](openspec/changes/honor-transitive-package-pins/verification.md)。普通解析按依赖名和准确 Git 来源选取应用锁与声明包独立锁；只有一方固定时遵从该提交，两方冲突则拒绝。显式升级分支须准确取得新提交并符合所有适用的独立锁，不能替库改锁。同一图不允许后续依赖替换已读取的检出。所有清单与锁（包括 Git 叶包）通过校验后才写根锁，解析失败保留相关锁文件或原本的缺失状态。
- 源码 `2f0542b`，仅修测试后的实测提交 `88f6e0c`。首轮夹具把另一条合法依赖的缓存行为误当作全局回滚义务；改用两个都已更新的独立父锁，保留混合冲突对照和检出断言。原 CLI 字节未变，直接依赖、传递菱形图、纯路径三例 3/3，变更与规范严格校验 2/2。两轮 Cargo 各清退本 Job 中一个未确认的附属进程，均核实归零。
- [ ] 未关闭 P0 modules 或 F04。未证明缓存回滚、跨进程并发隔离、系统写入失败或断电恢复、远端身份或真实持续监听；未跑整仓、其他平台或 GitHub Actions。

### Foshan 第四十八批局部稳定版

按 §0，能力域估算 82.24／82.96／78.98／87.8／0，即**总进度 65.70%，Windows 核心 82.61%，其他四平台本轮正式验收各 0%**，完整基础契约 1/25。仅标准库与工具增加 0.38 个百分点，加权增加 0.0950 个百分点。

- **已验：**[P0 strings／E02 日期模式的文本匹配](openspec/changes/match-datetime-pattern-tokens/verification.md)。实测提交 `5eb1a16`。月份、星期按完整名称推进，字面量逐标量匹配，不再把九月读成一月。星期只作标签，不校对日期。
- Windows 源码 VM 与严格原生各 15/15。45 行独立参考和原示例分别在源码 VM、无源码 ABI 2 冷包、自链接 Win64 PE 字节一致。五个拒绝场景各验三路，另四个只验 VM，共 19 次；七个选择器未跑。格式 3/3，专项严格规格 2/2。37 个 Job 最终归零，只有 Cargo 退出后清理了其自有编译辅助进程。
- **未验：**未关闭 P0 strings、E02 或运行时；未跑整仓、其他平台或 GitHub Actions。

### Foshan 第四十九至五十批局部稳定版

按 §0，能力域估算 82.24／83.32／79.33／87.8／0，即**总进度 65.87%，Windows 核心 82.79%，其他四平台本轮正式验收各 0%**，完整基础契约 1/25。运行时增加 0.36 个百分点，标准库与工具增加 0.35 个百分点，合计加权增加 0.1703 个百分点。估分针对已验能力，不按向量数计算。

- **W49 已验：**[普通 JSON 整数转换](openspec/changes/align-json-i64-coercion/verification.md)。实测源码 `b9456c7`，普通方法与自由函数共用完整有符号十进制解析，保留整数精度与原始字符串，拒绝非数字。VM 与严格原生各 4/4；12 对独立结果和不变的有序 JSON 数字读取对照在源码 VM、无源码 ABI 2 冷包、真实自链接 PE 三路通过。五个拒绝场景各验三路，另四个只验 VM，共 19 次。格式 2/2、专项严格规范 2/2。
- **W50 已验：**[八种 Base-N 模式与库存示例](openspec/changes/verify-baseenc-windows-corpus/verification.md)。实测输入 `30f174c` 只加夹具和规格，复用 W49 构建，不重新编译工具链。旧组 VM 与严格原生各 5/5。独立参考 152 行和库存示例分别三路逐字节一致；每路另核 96 项值级拒绝及输入不变。格式 1/1、专项严格规范 2/2。初次只读预检参数位置有误，修正后真实命令各执行一次。
- W49 只生成一次私有 Types、构建一次 CLI，32 个限时 Job 中 31 个自然归零，仅 Types 收回本 Job 内的编译辅助进程；W50 的 15 个 Job 全部自然归零。两组结束时均已确认无活动成员。
- **未验：**没有签收通用浮点解析、界外或非有限浮点、完整 JSON／有序 JSON、模组授权或裁剪。未关闭 P0 runtime、strings 或 E03；未跑整仓、其他平台或 GitHub Actions。

### Foshan 第五十一至五十二批局部稳定版

共同实测源码 `d9bea6818cabb27ef62ac3f855f42e5d6aae824b`。按 §0，能力域估算 82.48／83.46／79.51／87.8／0，即**总进度 66.00%，Windows 核心 82.98%，完整基础契约 1/25**。语言检查、原生运行时和标准库分别增加 0.24、0.14、0.18 个百分点，加权增加 0.13 个百分点。其他四平台本轮正式验收仍各 0%。

- **W51 已验：**[普通 JSON 方括号下标](openspec/changes/align-json-path-index-trim/verification.md)。25 个空白字符、复合读写、补位和删除，VM 与严格原生各 8/8；独立玩家存档五行及深度／增长两次拒绝均通过源码 VM、无源码 ABI 2 冷包、真实自链接 PE。普通键和 `Json.Order` 未改。
- **W52 已验：**[布尔 `match` 的冷初始化](openspec/changes/refine-boolean-match-initialization/verification.md)。同一 CLI 另验守卫求值、活分支的初始化错误位置、静态类型和覆盖；固定五行分别比对源码、无源码冷包和 Win64。按实测记录关闭本次小项，不勾基础契约。
- 两组合计 29 个实测 Job，根进程退出、两条输出流结束后全部归零；26 个自然归零，Types 编译、CLI 编译与定向 Rust 测试各只收回本 Job 的一个编译辅助进程。W52 两次预检均未启动任何 Job；修正脚本和产物定位后实际门只跑一次。
- **未验：**不包括全部 JSON、启动语义、普通异步、长稳、其他平台、整仓回归或 GitHub Actions。

### Foshan 第五十三批局部稳定版

按 §0，能力域估算 82.48／83.81／79.51／87.8／0，即**总进度 66.08%，Windows 核心 83.16%，完整基础契约 1/25**。仅运行时域增加 0.35 个百分点，加权增加 0.0805 个百分点；其他四平台正式验收仍各 0%。

- **W53 已验：**[冷包依赖重排的热状态归属](openspec/changes/preserve-linked-hot-slots/verification.md)。证明包文件树与已经检查的绑定未变时，包的打包序号交换不串热全局、带标记类字段和枚举；有变更或歧义时不执行候选初始化，保留旧代并可用合格候选重试。定向 Cargo 5/5 含三项真实归档与两项链接歧义；只验 ABI 2 冷包在 VM 嵌入入口换代，不代表外部来源认证、原生 DLL、全部热换或长稳。
- 首次严格规范因正文长度未通过，正文与场景整理后两项严格规范通过，不重跑 Cargo。四个限时 Job 均已归零，其中 Cargo 仅收回本 Job 的一个未识别辅助进程。未跑整仓、其他平台或 GitHub Actions。

### Foshan 第五十四至五十七批局部稳定版

按 §0，能力域估算 83.13／84.46／79.88／87.98／0，即**总进度 66.48%，Windows 核心 83.81%，完整基础契约 1/25**。四域加权合计增加 0.4030 个百分点。其他四平台本轮正式验收仍各 0%。

- **W54 已验：**[Win64 原子存档](openspec/changes/commit-win64-atomic-text/verification.md)。补齐父目录，独占同目录暂存，写全并刷新后用原句柄替换；失败不删别人的同名文件。VM 与严格原生各 3/3，65,548 字节磁盘成果三路一致，16 个预留候选占满时旧内容不变，真实订单报表原生输出两条。
- **W55 已验：**[双字段只读泛型类](openspec/changes/infer-readonly-class-pairs/verification.md)。按独立参数槽推断类型，构造按字段定义顺序求值；即使实参类型相同，getter 越槽也在约定跨度拒绝。定向 Rust 10/10，严格 Wang VM／原生各 1/1，11 行源码、ABI 2 冷包和真实 Win64 PE 同字节。
- **W56 已验：**[Wang 测试发现清单对比](openspec/changes/compare-checked-test-inventories/verification.md)。真实前后两份发现清单数量一样，仍定位三条原有可运行测试丢失或不再可运行及三条新增。VM／原生各 7/7，两个对比结果三路一致；发现状态不代表已运行、通过或已启用试验调度器。
- **W57 已验：**[嵌入回调结果](openspec/changes/check-embed-callback-results/verification.md)。在独立实测 `14a6d4a` 的真实 ABI v1 导出入口验证 4/4；回调错误优先，成功返回也必须符合当前静态标量类型。错误不会发布给后续 Wang 语句或覆盖调用者已有输出，已发生的回调不回滚。不改变 ABI 布局，也没有验独立 DLL 和 C#。
- 前三批在 `726e72a` 共用一次 Types、一次默认 CLI 并分组验收，W57 只跑自己的 Rust 定向组。50 个限时 Job 全部归零，46 个自然退出，4 个仅收回本 Job 的编译辅助进程。最后合并未修改这些组的生产文件，也没有触发全量、跨平台或 GitHub Actions。未验掉电耐久、全部泛型与 ABI、普通异步完整迁移。

### Foshan 第六十一批局部稳定版

按 §0，能力域估算 83.13／84.70／79.88／87.98／0，即**总进度 66.54%，Windows 核心 83.93%，完整基础契约 1/25**。运行时加权增加 0.0552 个百分点，其他四平台正式验收仍各 0%。

- **W61 已验：**[宿主持有嵌套子值](openspec/changes/retain-embedded-children/verification.md)。真实 ABI v1 导出定向 4/4，旧的借用访问不发行句柄；显式持有的子值独立归还，拒绝不新增句柄，异引擎不能读取。64 轮后句柄数回零。两项局部 OpenSpec strict 通过；三个 Job 均归零，只清理了 Cargo Job 自己的一个未识别辅助进程。
- **未验：**独立 DLL、跨语言宿主实跑、全部值类型或完整 ABI。本轮未跑全量、跨平台或 GitHub Actions。

### Foshan 第六十二批局部稳定版

按 §0，能力域估算 83.50／84.70／79.88／87.98／0，即**总进度 66.62%，Windows 核心 84.11%，完整基础契约 1/25**。仅语言检查域增加 0.37 个百分点，加权增加 0.0814 个百分点；其他四平台正式验收仍各 0%。

- **W62 已验：**[完整条件括号](openspec/changes/require-condition-parentheses/verification.md)。裸写与 `if (a) && (b)` 均拒绝，`if ((a) && (b))`、`else if (...)` 和 `while (...)` 保留原执行语义；`for` 与 `match` 守卫不变。Foshan 定向 7/7，以 Git 正式跟踪的 674 份王文输入检查新语法诊断，无遗漏；既有自举语料与故意错误样本的其他语法诊断单列，不代表整仓通过。
- 同一只构建一次的默认 CLI 复核具体拒绝跨度、格式与定向 OpenSpec。严格 VM 通过，同一正例在源码 VM、源文件已移出目录的 ABI 2 冷包和真实 Win64 PE 输出完全一致。没有重建或替换 AOT 运行时对象。12 个限时 Job 均归零，10 个自然退出，另两个仅收回本 Job 的一个编译辅助进程。
- **迁移：**旧源码若有裸条件，应给完整表达式补括号后重建。没有跑整仓执行、其他平台、未检出的编辑器子模块或 GitHub Actions，语法验收不等于完整基础契约关闭。

### Foshan 第六十四至六十五批局部稳定版

按 §0，能力域估算 83.50／85.03／79.98／87.98／0，即**总进度 66.72%，Windows 核心 84.28%，完整基础契约 1/25**。运行时、标准库域分别增加 0.33、0.10 个百分点，加权增加 0.1009 个百分点。其他四平台正式验收仍各 0%。两批保留各自真实源码祖先，没有在合并后重跑整组。

- **W64 已验：**[字符串标量与字节窗口](openspec/changes/check-string-scalar-contract/verification.md)，实测 `eb302452`。源码、独立无源码 ABI 2、Win64 自链接输出固定 298 字节；各 18 个非法编码和 5 个边界拒绝，另有两项静态裸索引拒绝。组合、ZWJ、内嵌 NUL、快照与比较均按明确单位。Win64 文件系统另有旧码页入口，仍不能证明所有公开字符串有效。
- **W65 已验：**[C 宿主 ABI 握手](openspec/changes/check-embed-abi-before-init/verification.md)，实测 `1460221c`。同一 Win64 DLL 与真正独立 C11 进程验证接受同版、拒绝五种错版或错尺寸、显式字符串长度、回调及不透明子值所有权。布局 1/1，独立进程成功后归零。不是静态模拟；也不代表全部 Wang DllImport 签名或完整 C03。
- **W60 / W63 已验：**[离线复算](openspec/changes/verify-local-archive-bytes/validation.md)和[检查包身份裁切](openspec/changes/prune-by-checked-package/validation.md)，实测 de061b41。Foshan Win64 定向 Rust 7/7、实际 CLI 5 次、严格规格 4/4。三次 Cargo 仅收各自 Job 剩余成员；所有 Job 最终归零。初版编译失败保留。仅适用于本地路径依赖场景和已验证的精确直接包选择，不替代完整模块契约。
- **W58 / W59 / F2 已验：**基于同一真实候选 483666f5。Win64 宽路径与遍历、混合布局、静态 void 槽和脚本行为分组验证；同一编译器复用，文件／值的真实源码、无源 ABI 2、PE 见对应验收。旧码页不可表示的 ANSI 叶明确拒绝。OpenSpec 首轮长度告警保留，仅补验规范；没有重跑产品测试。P0 strings、layout、nullability 都未签收。
- **显式逐版记录迁移已验：**[WNGR1](openspec/changes/migrate-explicit-record-chain/verification.md)，Foshan 上实测 517a8461 的 Rust 宿主 10/10，修订规范纯文档后 2/2；首次长度告警留档。合并前未重复 Cargo。未扩展 C ABI 或自动迁移，不代表其他平台或持久化热换已验。
- **Windows 基础模块契约已验：**[声明包／应用传递双锁](openspec/changes/reconcile-durable-transitive-pins/verification.md)。Foshan 首候选只验过拒绝组；健康组因测试进程守卫过早判定而保留失败。更正后健康/拒绝两条图验证在 32 个私有子 Job 中实际通过，两份规范校验通过。与 W46 的离线真实检出和 W60/W63 归档／裁切证据共同覆盖默认模块语义；不归因发行、动态插件绕过或全平台。
- **8 字节紧密行、YAML/HTTP、DLL 已验局部：**同一实测 212e0066 的 Windows 编译器；[紧密行 3 路](openspec/changes/align-eight-byte-packed-locals/verification.md)、[引号](openspec/changes/validate-native-yaml-quoted-scalars/verification.md)及[HTTP](openspec/changes/fix-native-http-response-lengths/verification.md)输出按原字节核对；[DLL](openspec/changes/check-dll-signatures-before-binding/verification.md)的实际 PID 和 void 表明三路确实调用本机约定。单组 CLI/DLL 产物复用，不归因新存档实现、ABI 运行时资源隔离、完整布局、字符串或其他系统。
- **Windows 默认嵌入 ABI 与 WNGR1 基础契约已验：**实测 e5cff8da 的 [Rust 宿主隔离](openspec/changes/hide-internal-resources-from-embed/verification.md)三项过，真实 DLL 供独立 [MSVC C 宿主](docs/portable-records.md)写入、迁移、读取三次分进程使用。目标原有 62 字节，迁移成功后为 66 字节，原始 50 字节始终不变；失败保持旧目标和活引擎。未将通用热换、非 Windows 或其他 FFI 约定签收。
- **O1 与 Any 原生窄门已验：**共用编译器实测 5c162e9f；[局部引用记录](openspec/changes/own-local-arc-records/verification.md) 的核心弱引用和 SSA 清理定向通过，源码／独立 ABI 2／真实 PE 一致；[Any 转字符串](openspec/changes/guard-native-any-string/verification.md) 的不明来源只做生成前拒绝，不运行异常样本，健康三路一致。两组不证明任意析构或动态 JSON。
- **Windows 固定项目增量验收：**[原始定向记录](openspec/changes/serve-incremental-local-checks/verification.md)，4dc96a5 的同一个真实 CLI，31 项暖／冷输出逐字节一致（另包括拒绝与恢复），25 个受检编辑 p95 16.9504 ms；冷启动不计入延迟。原生两项缓存验证覆盖真实 COFF 重用、内容／依赖／授权等失效和坏记录安全拒用。未执行项目。
- **复合赋值定向验收：**[原始记录](openspec/changes/check-compound-number-operands/verification.md)对应实测 8fc73f79。源码／隔离 ABI 2／真 Win64 PE 各 17 行 108 字节。五组 46 处坏组合只作检查；窄除宽 256 和宽浮点最后写回等真实用例通过。未将 P0 numbers 全部签收。
- 未跑整仓、跨平台或 GitHub Actions；此前单分支临时 PowerShell 路径假设未重跑已通过的 Cargo。所有前置 Windows Job 最终清零。

- **有序 JSON 局部验收：**[原始记录](openspec/changes/guard-native-ordered-slots/verification.md)对应 Windows 实测 dc61c9de。编译器 4/4，VM 与原生的有序 JSON 测试分别 4/4，独立消费者三路各 135 字节完全一致；拒绝只在检查阶段验证，未运行。仅支持原生可追溯局部槽，未验动态坏输入或整仓。总进度估算 67.83%，Windows 核心 85.69%，5/25 基础契约。

- **固定 POD 步幅与写窗联合验收：**均实测 86db3871 的同一 Windows CLI。[布局记录](openspec/changes/stride-inline-pod-fields/verification.md)保留首轮仅定位断言错误，后来仅纠正该项并执行首次剩余组，累计核心 24/24。布局 13/13、[写窗](openspec/changes/add-checked-write-window/verification.md) 9/9，独立三路输出分别完全一致；非法别名只检查不执行，未把读窗的越界实测当成本轮写窗结果。未改 C 或内嵌对象，未跑整仓或跨平台。估算总进度 67.99%、Windows 核心 86.01%、基础契约 5/25。

- **冷包诊断与标量浮点联合验收：**同一真实 Windows CLI。浮点使用 922246a7 生成的测试镜像首次运行，源码、无源 ABI 2 和 Win64 PE 各 29 行 279 字节；JSONL 测试只订正独立语句跨度应包含分号（57fe0642），复用同一实际 CLI 后通过，核对三路的正常返回、显式退出、启动和运算失败。两项严格变更与两份严格规格通过。仍无整仓或跨平台结果。总进度估算 68.13%，Windows 核心 86.11%，完整基础契约 5/25。

- **动态类、任务分类、初始化和异步视图 · 联合验收：**Windows ca9c60c0 实测 AOT 6/6 与类恢复定向 10/10；受证任务只验证分类、兼容 COFF 和缓存身份，未运行任务样本或启用新运行时。另用 4659fc7f 实测核心 8/8、初始化与异步视图消费者 10/10、严格规格 3/3，各自真实源码／无源 ABI 2／Win64 PE 输出一致。总进度估算 68.43%，Windows 核心 86.65%，完整基础契约 5/25。未运行整仓或跨平台。

- **Windows 基础布局签收及接口／视图补证：**O2 实测 11ebc055，核心 11/11、AOT 清理控制流 1/1、12 项定向门禁；三路 26 字节一致。保留首次编译被三个返回包装错误拦下且未运行测试的记录；实际成功二进制修正后才生成。a35189a6 静态视图与接口核心 10/10，真实接口三路各 6 字节。只签当前的 Windows 逻辑值布局，不含外部 ABI、非 Windows、一般内存或整仓。估算 68.65%／Windows 核心 87.04%／基础契约 6/25。

- **Windows 基础字符串签收、整数位宽补证：**以 W58/W64 和既有公开字符串来源检查为主证；d611098e 的 YAML 文本、普通标量及共享 JSON 数字正控 10/10，实际源码／无源 ABI 2／Win64 PE 各 624B。Types C 编译成功，监督器因唯一自有辅助进程到时回收结束，未重编；CLI 和所有消费者自然归零，见原验收。30191f40 的整数检查 4/4，正例三路各 22B，并过两项严格规格。交付估算 68.85%／Windows 核心 87.31%／基础契约 7/25，未跑整仓或其他平台。

- **受检局部扩容、可选 float32 列和查询别名：**扩容实测 de81f4fa、核心 6/6、真实三路 19B 相同，消费者 5/5 与严格规格；首次仅产物定位脚本误拒，不重编，复用冻结测试实物。Types 和附属 C 编译成功，附属进程经所属 Job 回收，不记自然退出。9dc48402 验注册和查询别名共 7 项及 14 项消费者／规范，真实 4 模块冷包和 PE 输出一致；权限拒绝只检查，索引自锁只补索引、不重跑。总估算 69.09%、Windows 核心 87.60%、基础契约 7/25；未跑整仓或其他平台。

- **Windows WaitGroup 与复制双授权联验：**906cdc6f 的同一 CLI 内嵌实际新 Sync 与 Types。WaitGroup 五步与两规范、复制八项均通过，真实源码／无源 ABI 2／Win64 PE 各为 29B、8B 原样一致；复制权限另 7 项纯决策，不访问文件。三项对象／策略夹具编译已通过，附属工具进程的归属回收与应用自然退出分开留痕。未跑整仓或跨平台。估算 69.27%／Windows 核心 87.87%／基础契约 7/25。

- **Windows 反射构造、接口初始化和 VM 列存储：**766ace48 的反射 5 项检查、5 项正常三路步骤与 1 项规范通过；三模块无源 ABI 2 与真实 PE 输出 8B 一致。618aefcb 的一跳接口只做 5 项静态和 2 项严格规范，未执行拒绝。ddb8ff45 的单项 VM 探针实测百万行有效长度、容量和单块请求 4,000,000 字节，固定元数据 310 字节，8 个可归属存活请求；不外推原生或全程无临时分配。估算 69.40%／Windows 核心 88.04%／完整契约 7/25，无整仓或跨平台。

- **Windows 条件括号与热更启动程序所有权：**公开主线 c0733573。可选 Wang 解析器 c3c526da 通过 3 项定向与 2 项严格规范；启动第一个 Program 移交 fa1907ba 通过内进程用例与 wang-host 库编译检查，不算真实 watcher、DLL 或自举验证。无整仓回归；当时估算总 70.90%／Windows 核心 90.20%／完整契约 7/25。

- **Windows 共用一次 CLI：受检 Any 整数和 CLI 表格边界。**源码合成 2286c3e5；[Any](openspec/changes/recover-any-integer-family/verification.md)独立定向 8/8，与共享 CLI 上 7 项门禁，源码／无源 ABI 2／真实 Win64 PE 均 31 字节。[表格](openspec/changes/preserve-cli-table-cells/verification.md)10 个门禁，普通与原生库测试各 17/17，实际三路均 639 字节。所有本批应用归零；未执行拒绝样本或整仓回归。估算总 70.97%／Windows 核心 90.27%／完整契约 7/25。

- **Windows 冷初始化、受检热更与原生强引用替换：**N4 5/5、两项严格规范，只跟踪已推断函数槽。内存热更 V1 在首次测试访问错误后仅修改测试，实测 5/5、两项严格规范；独立可信单拥有者入口。原生局部强引用 3 项 IR 检查，合成批次 6c63d4df 同一 CLI 上核对源码／ABI 2 冷包／真实 Win64 PE，验证在替换时先取得新值以及最后释放活槽。未做整仓或跨平台回归。估算 71.18%／Windows 核心 90.68%／完整契约 7/25。

- **Windows 冷初始化、共享执行图与可信管道热更：**同一实际 CLI 的受测合成 dd9ab5c5；N5 局部与相邻检查 19/19，CFG 3/3 拿到正式入口的真实短路图，预览命令 5 项定向及真实独立 Windows 管道会话通过。源码／无源 ABI 2／实机 Win64 的两个健康样例各一致；没有全量或跨平台回归。估算 71.44%／Windows 核心 91.05%／完整契约 7/25。

- **Windows 局部紧密列表、Result 清理与已证全局回调：**同一 ed18e3ef CLI 一次构建；列表核心 5/5、11 个消费及规范步骤，三路各 111B 和独立小扩容 3 分配／3 释放／296B。Result 初次 CLIF 身份比较失败，仅修测试以追实际别名和控制流；3/3 后三路各 33B，规范正文长度问题单独修复，不重跑程序。N6 回调核心 10/10 两严格规范。未运行整仓或跨平台。估算 71.72%／Windows 核心 91.51%／完整契约 7/25。

- **Windows 标量直调与自有宿主退出：**共享 CLI 实测源码／无项目源文件 ABI 2 冷包／真实 AMD64 PE 各 12 字节一致，并以单个健康原生测试验证诚实的测试模式执行。实际 CLIF 四项原先成功，单独修正测试入口后仅复验原失败项。另有 VM 自有工作线程 3 项及实际 Rust ABI2 宿主 4 项，通过归档换代与真实关停，不做 DLL 卸载。无整仓或跨平台回归；估算 71.98%／Windows 核心 91.96%／完整契约 7/25。

- **Windows 局部读借用、精确整数幂、冷根证明：**第一轮 d64f64e6 构建在三个 Cranelift 立即数载体类型上停止，无新 CLI 或消费者启动。固定父节点后仅改 AOT 三处载体，保留无符号谓词；实测 0d17958f 产生同一共享 CLI。View 三路 87B，Pow 三路 27B；两个小组的定向规范通过。冷根 9 个纯检查型回归和 2 个规范，未运行全量或跨平台。估算 72.19%／Windows 核心 92.28%／完整契约 7/25。

- **Windows 请求世代与冷初始化范围：**1f028c6d 实际宿主 Rust 3/3、两项严格规范，新请求 227 先于旧请求 117，并实测原代之后退役；不是共享可写状态或 DLL。0407d490 实测纯检查 4/4，首次 canonical 严格规范仅因章节长度失败，同义调整后两规范通过，未重跑编译。估算 72.44%／Windows 核心 92.71%／完整契约 7/25，无整仓或跨平台。

### Foshan · 受检配置及代码一起提交、冷启动循环控制

- Windows x64 两组独立证据：[宿主热换](openspec/changes/stage-configured-host-requests/verification.md)原始源码 16f9e8c，3/3，另两项严格规范通过；同一稳定调用中旧请求先进入 Wang，新请求以新代码和新配置返回 252，旧请求仍返回 22，之后旧代退役。坏配置与陈旧候选均不触发切换。
- [冷启动循环控制](openspec/changes/prove-cold-range-loop-transfers/validation.md)原始源码 3076d40，7/7，另两项严格规范通过；验证字面量 int32/int64 区间的已证步进、同目标退出、作用域恢复、预算与未证路径。没有执行 Wang 语料或改变 VM/ABI；无需重复上一批的冷启动范围用例。
- 当轮估算 72.53%，Windows 核心 92.90%，仍 7/25。只按已有权重上调语言 0.12、运行时 0.27、验收文档 0.08 个百分点；未跑整仓、跨平台或生产验收。

### Foshan · 共享 Win64 CLI：独占视图、定宽位移、原生区间

- 同一实测源码 8e601d37，仅构建一次 Win64 CLI，SHA 2ACA4AA815F7C773CCF3DB224D48A1C8EDAC8947533EFDA8C25409C31DD15038，归档了实际 Core/AOT/CLI 依赖及新聚合依赖；本批与上一批已独立验证的宿主、检查器改动通过 Git 树核对合入，未把独立证据描述为在同一测试进程运行。
- [独占写视图](openspec/changes/add-exclusive-packed-write-spans/verification.md)核心 6/6、共享 CLI 局部 7/7，三路各 108 字节。[定宽位移](openspec/changes/check-fixed-integer-shifts/verification.md)核心 4/4、共享 CLI 五项及专用严格规范通过，三路各 82 字节。[原生有符号区间](openspec/changes/execute-native-scalar-i64-range/verification.md)首轮三项中 VM 通过，两项结构测试在修正测试断言及可达性后单独复验通过，不重跑已绿用例；五项健康消费及专用严格规范通过，三路各 29 字节。
- 合齐三个变更条款后只运行一次共享 foundation strict：规范 SHA B4F0B56ED1F9189818F0CB22C8CC867D24799C415AC7990E56013548457D5934；真实进程 PID 49548，自然退出码 0、双 EOF、无残留；Job SHA F8EDFA1979C89AF64F2989A3EC2C32126E11AF446A3B6FDAE342F967AF13AF7D。仅局部 Windows 验证，没有跑整仓、跨平台或生产验收。
- 当轮估算 72.74%，Windows 核心 93.22%，仍 7/25。语言、运行时、库及工具、验收文档分别上调 0.34、0.30、0.19、0.18 个百分点；不把有限的视图、数字或 IR 子集当完整契约。

### Foshan · 恢复当前归档不重启、普通扩展参数进入冷启动检查

- [归档恢复](openspec/changes/skip-installed-archive-restores/verification.md)原始源码 3b1c208。实际 Windows CLI PID 77628 拒绝不兼容候选，恢复当前归档字节保持普通和热状态计数，无安装或重启动作，随后装入真实不同包并退出。另有确定性观测用例核对待提交候选被恢复包替换、不同包装入后可换回以及非归档装入清除旧记录。2/2 与两项 strict，通过首轮；未声称 DLL、原生宿主或 watcher 线程 join。
- [普通扩展参数](openspec/changes/prove-cold-extension-interface-arguments/verification.md)原始源码 bd04f039，实际 4 项扩展测试和 5 项直接调用对照，另两项 strict；只验证检查器，不执行 Wang 样本。普通、直接已解析调用使用同一操作数序列，未知转发仍不推断。
- 中英文 README 和安装指南已区分历史公开 tag 与未发布的本地开发包。Windows 的实际安装、升级和回滚仍待 §10；这次未运行安装器或更改系统设置。当前按实际语言／运行时结果估算 72.85%、Windows 核心 93.44%，完整契约仍为 7/25。

### Foshan · 共用 Windows CLI：固定数组动态读、Range 提前返回、Fma32

- 一次实际构建（源码 7d9e833d，Win64 CLI SHA 8829E47324614D7ABA727C57D44429FEA19F79E82FD40A13A3B85B2E83BDC041），三组均实跑源码、无源码 ABI 2 及独立 Win64 PE。[固定 POD 读取](openspec/changes/read-runtime-inline-pod-indices/validation.md)核心 9/9，健康三路各 90 字节；先做的四步未因门禁错期待读取头而重跑，只续跑尚未启动的冷包、PE 及两项 strict。[Range 提前返回](openspec/changes/return-from-native-scalar-range/verification.md)核心 3/3，健康三路各 19 字节；[Math.Fma32](openspec/changes/fuse-checked-binary32-multiply-add/verification.md)核心 4/4、真实 Win64 对象检查 1/1、健康三路各 127 字节。Fma32 与 Range 的各自变更 strict 单独通过。
- 合齐条款后的共享 foundation strict 只跑一次：规范 SHA 73D0E670A5D563A44C10FEFB07734CD3C1FD0EF77D2C3BEC13D5F6BBA9DB5B18；PID 35012，自然退出 0、双 EOF、无残留；Job SHA 804691122C5CFCEB155CD18AC4135A465D5CB17DE7DF6D26D72ACCE40423AA64。固定 POD 的 canonical type-system-generics 是另一规范，单独核对。未重跑旧样例或整仓。
- [普通 VM 任务账本](openspec/changes/quiesce-failed-root-invocations/verification-ordinary-vm-ledger.md)3/3，仅在测试显式启用，分别确认任务终态和实际工作结束后才退账；默认根失败、计时和挂起续体仍未接入。[发布校验前置](openspec/changes/require-windows-release-checksums/verification.md)实际脚本 AST 顺序、9 个隔离校验和两项 strict，通过的是发布版选择前置与包摘要检查，不是实际安装器生命周期，也未部署站点。这两组分别验证，不能说使用上面同一个 CLI。
- 当轮估算 73.09%，Windows 核心 93.79%，完整契约仍为 7/25。语言／运行时／库及工具／验收文档分别加 0.33／0.37／0.25／0.22 个百分点。没有运行 GitHub Actions、Windows 整仓、跨平台或生产验收。

### Foshan · 双缓冲、整数 SIMD 掩码、共享整数转换

- 同一实测源码 af424038，一次离线构建实际产出 Win64 CLI（SHA DBCB35E250B98DAEE30E38927F4DF13A1B22038A10CB9C387F4C0416832A8C82）及真正的同源宿主 DLL。Dylib 的实际编译单元依赖文件与聚合目录中同名、实际属于静态库的文件分开留证，没有为后者重编。
- [双列独立存储](openspec/changes/admit-paired-packed-float32-owners/validation.md)、[整数 SIMD 掩码](openspec/changes/lower-simd-integer-masks/verification.md)、[显式整数转换](openspec/changes/execute-shared-integer-register-casts/verification.md)各自的源码、无源码 ABI 2、真实 Win64 PE 核对 120、48、33 字节。双列定向 Core 5/5，原生命令只在同一个安静 PE 上开启正确的 WANG_AOT_MEMSTATS 补测，实际分配释放 5/5、440/440 字节、余 0、峰 440，没有重新链接。SIMD 核心 3/3、向量对象 1/1；Cast 检查／真实 CLIF／健康 VM 5/5，不运行回退样本。
- 三项 change strict 及 SIMD 的 canonical type-system-generics 均通过；合齐后的 foundation 仅验一次：规范 SHA 713D80214EA6A9087B34A6853CE0719B17FE013B83D69382F941D0E60D8D6B7C，PID 29432 自然退出 0、双 EOF、无残留，Job SHA 4B098A6A16281B0995DE0111498196E96A03717E4D3C1F18B2ECB478A27F372D。
- [计时回执](openspec/changes/quiesce-failed-root-invocations/verification-direct-vm-deadline.md)的唯一新增测试证明真实活动数减少后才退账；[挂起回执](openspec/changes/quiesce-failed-root-invocations/verification-resumed-vm-frame.md)保留 PC0 一次原始通过、重复挂起的夹具调整后仅复验该项通过，不重复其它测试。默认根处理不变。[MSI 真实输入预检](openspec/changes/preflight-windows-msi-inputs/verification.md)与历史惰性头部验证互补，当前只校验同源真实输入的角色、架构和哈希，没运行任何载荷、WiX 或安装。所有这些分别留证，不把组件的局部证明当作共同执行或生产签收。
- 当轮估算 73.33%，Windows 核心 94.14%，完整契约仍 7/25。语言／运行时／库及工具／验收文档分别加 0.37／0.33／0.23／0.21 个百分点。没有跑 GitHub Actions、整仓或其他平台。

### Foshan · W69 写子窗口、Float32 SIMD 尾部、冷初始化直接接口实参

- 最初共享构建在私有入口穷举分支遗漏 Fma32，实际退出 101，无新 CLI；只补显式保守拒绝后冻结 caa630a6 源码，实际新 Win64 CLI SHA 16D072F6FE782C0AE43DA86A72AF0C63887034896079C9A15B1A1986E222D1ED。新产物与实际 Core／AOT／CLI 单元及聚合依赖文件相互绑定；第一次失败缓存没有冒充产品。默认入口仍不启用私有回收。
- 同一 CLI 实跑[独占写子窗口](openspec/changes/reborrow-packed-write-subwindows/validation.md)、[Float32 向量尾部](openspec/changes/check-simd-float32-tail-windows/verification.md)、[冷初始化直接接口实参](openspec/changes/check-fresh-initializer-arguments/verification.md)的真实源码、与松散源码隔离的 ABI 2 冷包和独立 Win64 PE，对应原始输出 124、113、6 字节完全一致。前者的三项 Core 检验独立完成；SIMD 第一次两个断言预期不符，修正测试后只重验两项，真实 AMD64 结构检查一次通过。冷初始化另外五项检查器测试通过，拒绝样本从未运行。
- 三个定向变更严格检查最终通过；规范只重复首次缺少 SHALL 措辞的写子窗口变更及 foundation，已通过的 language-core、type-system-generics 和 distribution 没有复跑。真实独占范围未扩大，三条健康执行路线没有重跑。
- [私有 VM 失败回收](openspec/changes/quiesce-failed-root-invocations/verification-private-vm-scope-close.md)在源错误、晚绑定和物理清理延期三例核对首错、作用域及超时，尚未接入默认公开路径。[本地离线输入](openspec/changes/select-offline-windows-release/verification.md)的 14 项与原在线校验 10 项均通过；只运行静态和惰性暂存验证，不安装、不实际激活、不改 PATH、不签名。真实 MSI 安装／卸载与真实升级回滚仍须在隔离 Windows 环境验收。
- 当轮估算 73.59%，Windows 核心 94.60%，完整契约仍 7/25；语言／运行时／库及工具／验收和文档分别加 0.48／0.44／0.08／0.37 个百分点。只做 Windows 本机定向组，未启动 GitHub Actions、整仓回归或其他平台验证。

### Foshan · W70 有限正式入口回收、复制与显式数值模式

- f2378869 同一次本机离线构建产生 AMD64 CLI SHA 0B8A7FC7140D954864DB2A635591FE353A446B73D279E6D7969296733E7353BC 和真实同源 Host DLL SHA 15402DD1D5BC62B50DA64F9D1E7BA42600A5DC2EBEB7FE44A4BEFE5CEF879A27。两种产物均可追溯至实际构建事件与正确的编译单元；宿主同名静态库依赖文件不冒充 DLL，未重编或执行 DLL。
- 已证明的一次性源码及真正隔离的 ABI 2 冷包，在新建 StdHost、受检入口和任务归属受证的情况下，实际受控根错误保留第一诊断和已有的 text／JSONL 各自格式；有限冷包和源码的正常退出保持旧结果。包装器漏初始化 Windows Job 的第一次尝试没有启动产品。未证外部效果、watch、嵌入、原生失败后复用及不可中断宿主调用不算完成。
- [双所有者复制](openspec/changes/copy-checked-packed-windows/validation.md)先查完整窗口才写；[显式二进制 32 位 SIMD](openspec/changes/canonicalize-explicit-float32x4-arithmetic/verification.md)只在新指令上正规化算术 NaN，普通高速算术和原始数据运输不变；[布尔值 match 选出冷接收者](openspec/changes/check-cold-bool-match-receivers/verification.md)用受检两臂、可达性和名义类型确定读取边，不扩展不受证动态调用。三项各自源码、无源码 ABI 2 与真 Win64 PE 输出逐字节一致（201/233/6 字节）。根门禁校验已更正 Packed 夹具行数为 27，201 字节与独立 SHA 不变；未重复运行健康三路。SIMD 原生结构首轮断言误算了不可达的取消返回，只复验该检查；Core 原过用例未重跑。
- Windows 激活补偿用实际私有 NTFS 联接配合模拟 PATH 的 10 例验证，旧离线 14 和在线 10 兼容检查通过；真实 CLI+DLL 只过了输入预检，不运行载荷、不使用 WiX、不签名、不创建或安装 MSI。真实安装、用户注册表、回滚、新登录后的 PATH 和卸载仍需在隔离 Windows 来宾中验收；独立四类 canonical 严格检查也通过。
- 当轮估算 74.02%，Windows 核心 95.38%，完整契约仍 7/25，Windows 尚未整体签收。语言、运行时、库／工具、验收分项各加 0.49、1.06、0.14、0.42 个百分点；未运行 GitHub Actions、整仓回归或跨平台验证。

### W76 · Foshan / Windows x64

本地产品源码 2efdd12f5155c1089dd38e00c40d9c226187ac5e。详见 [W76 局部验收记录](docs/windows-w76-validation.md)：三个健康程序三路对拍、独立 C 调用、12 项 Rust 局部用例和 6 项 strict。首轮编译辅助进程回收及 SSA 断言失败保留原始记录；未重复通过的应用或测试。主线阶段估算总进度 74.91%，Windows 核心 96.58%，完整基础契约 7/25；其余四平台本轮未做正式验收。

### W77 · Foshan / Windows x64

[本机证据](docs/windows-w77-validation.md)保留 W77 真实构建、17 项局部用例、5 项 strict、10 项 SDK 模拟检查、五个应用三路对拍、ZIP 字节级一致和解包 C 调用。Join 仍仅测试开启；总进度估算 75.12%、Windows 核心 96.78%、完整契约 7/25。没有全仓、安装、发版或跨平台正式验收。

### W78 · Foshan / Windows x64

[W78 本机证据](docs/windows-w78-validation.md)保留早期真实诊断、修复版阶段产物、14 项定向测试、3 项局部 strict 和四个应用三路结果。总进度估算 75.30%、Windows 核心 96.99%、完整基础契约 7/25；尚未运行完整 Windows 或跨平台验收。

### W79 · Foshan / Windows x64

[W79 本机证据](docs/windows-w79-validation.md)记录同一份 CLI 的四个程序三路结果、7 项定向测试、4 项 CLI 行为检查和 3 项局部规范。总进度估算 75.61%，Windows 核心 97.26%，基础契约 7/25。未跑整仓、跨平台或 GitHub Actions。

### W80 · Foshan / Windows x64

[W80 本机证据](docs/windows-w80-validation.md)记录普通 Join 真实挂起和完成、三个程序三路一致、两项定向 Rust 用例、两项清单调用、两项局部规范及 MSI 封存。总进度估算 75.96%，Windows 核心 97.74%，完整基础契约仍为 7/25。未做整仓、安装或跨平台验收。

### W81 · Foshan / Windows x64

[W81 本机证据](docs/windows-w81-validation.md)按实际工件分别记录：原候选 `75de9cdb` 的 CSV 和枚举三路、只读包图、普通 Join 观察者取消、AOT COFF 和实际 SDK/C 调用；以及 `d036026d` 最小修正后受影响的有符号 int64 定向用例和三路实测。保留原 `E_VALUE_LAYOUT` 失败、独立 SDK C 进程自然退出及首次 MSVC 组非自然清理。仅一个局部 strict。总进度估算 76.15%，Windows 核心 98.00%，完整基础契约仍为 7/25；未做整仓、安装、正式 Windows 或跨平台验收。

### W82 · Foshan / Windows x64

[W82 本机验收](docs/windows-w82-validation.md)记录实际自有 worker 收尾、两项 Rust 局部测试、两份 Wang 三路样例、离线只读计划、托管 checked 初始化及一项局部规范。总进度估算 76.36%，Windows 核心 98.24%，基础契约仍为 7/25。

### W83 · Foshan / Windows x64

[W83 本机证据](docs/windows-w83-validation.md)记录六项并行改动、同源 Windows CLI/Host/Embed 构建、五项 Rust 定向用例、四份程序的源码／隔离 ABI 2／真实 Win64 PE 分别对拍、托管子句柄保留及两项局部严格规范。总进度估算 76.56%，Windows 核心 98.40%，完整基础契约 7/25；未跑 GitHub Actions、整仓、正式安装或其他平台。

### W84 · Foshan / Windows x64

[W84 本机证据](docs/windows-w84-validation.md)记录六项并行改动、同源 Windows 构建、六项 Rust 定向用例、三份程序三路对拍、两路 VM 任务消费者、真实托管存档和两项局部规范。保留 Core 原始通过、私有输出语法检查拒绝和后续仅运行原先未启动的 AOT／CLI；未重编或重跑已通过的 Core。总进度估算 76.79%，Windows 核心 98.60%，完整基础契约 7/25。未跑 GitHub Actions、整仓、正式安装或其他平台。

### W85 · Foshan / Windows x64

[W85 本机证据](docs/windows-w85-validation.md)记录六项并行改动、六项精确定向 Rust、四份程序三路证据、Arc 两路对拍、两项局部规范和真实 ABI2 宿主热更。新旧版本各自执行正确，保留旧状态，watcher 与 16 个受控 worker 正常退出。保留前置检查拒绝与实际 Core 通过记录，续验未重复已通过的路径。总进度估算 77.00%，Windows 核心 98.83%，完整契约 7/25；未跑全量、正式安装、跨平台或 GitHub Actions。

### W86 · Foshan / Windows x64

[W86 本机证据](docs/windows-w86-validation.md)记录六项并行改动、十项 Rust 定向测试、三份程序源码／无源码归档／真实 Win64 一致、双 Arc 两路、已安装依赖离线核对和实际 Rust 热更旧代释放。总进度估算 77.24%，Windows 核心 99.03%，完整契约 7/25。未跑整仓、正式安装、跨平台或 GitHub Actions。

## 旧版远景

> 以下完整保存原 2.0 远景文档（Git blob `d139ba6ace38379e403bdaaeb8766d2d3c9c5042`）。其中的目标、编号和勾选是历史资料，不是第二份计划、对外承诺或当前验收指令。

# Wang 2.0：语言优先，五类平台，游戏全生命周期

> [PLAN.md](PLAN.md) 是唯一执行与打勾清单。本文件只定义可对外承诺的架构、平台和产品进阶。先完成 Wang 语言自身，先验 Windows，再扩展其余当前平台。任何尚未承诺的旧实现、内部格式和旧运行架构都可完全重构或退役，不为兼容它们保留两套系统。

## 1. 游戏全生命周期，不是“什么都塞进语言”

- [x] **P0 已定路线**：Rust 编译器与 VM，不安排 Wang 编译器自举；库、上层工具、应用逻辑用 Wang，实现所需的底层原语可用 Rust 或原生代码。统一检查与执行契约；Cranelift 当前是正式原生后端，VM 和 AOT 有明确边界，旧源码导出不再支持。
- [ ] **L0 语言必须先闭合**：Typed IR/CFG、寄存器 VM、对象布局、所有权、原语/调度、显式错误、安全 FFI、泛型/反射/AOT 元数据、SIMD/Span、异步 I/O、确定性和 Agent 结构化接口按 PLAN 逐项证明。消费者仅用于验证需要，不把扩展引擎功能抢到语言主线前面。
- [ ] **L1 工具反馈闭合**：开发优先热重载与增量，复用编译进程与内容/依赖缓存，冷/热可复现。写代码后能增量编译、热换、查询状态、读日志/Profiler/测试再迭代；不只优化编译器生成代码速度。
- [ ] **L2 运行模型可验证**：不引入追踪式 GC STW；生命周期由 struct/所有权/ARC/Weak/Arena/Pool 管理。热路径成本用真实分配、锁、析构和帧尾延迟证明；不以无追踪 GC 声称实时零停顿。

| 层 | 职责和边界 |
|---|---|
| Wang Language / Compiler | 类型/泛型/布局、Typed IR、诊断、缓存、寄存器 VM、正式 AOT；区分公共语义、目标描述和原生 SDK 胶合。 |
| Wang Runtime / Stdlib | 对象生命周期、统一 Task/Job 与异步原语、FFI、可裁切反射/热更、文件/网络/数学/容器/日志；资源和权限显式。 |
| BlackEngine / wang-gui | ECS、场景/变换、渲染/RHI/UI/物理/动画/音频；插件和 GPU 功能不进入编译器。 |
| 编辑器 / 资产 / 服务工具 | 资源导入、场景制作、配置/编译/增量、房间/RPC、测试和数据监控，按语言接口独立分发。 |
| Build / Agent / 商业 SDK | 可编程测试、可复现打包、诊断、签名/版本发布；登录、广告、支付、归因和 SDK 只做独立消费，不进语言语义。 |

## 2. 当前交付只包含五类平台

| 平台 | 交付验证和本阶段顺序 |
|---|---|
| Windows | 第一验收平台。先在 Foshan x64/MSVC 走通真实语言 VM、AOT、FFI/工具/开发热换，默认原生；ARM64 是同 OS 的独立架构验证，不用 x64 代替。 |
| macOS | Windows 功能闭合后用真实 Apple Silicon/native 和承诺的 x64 宿主验证；Darwin 链接与平台 SDK 独立。 |
| Linux | Windows 功能闭合后，先 Kiri 验证 x64 静态自包含产物，再验证承诺架构与实际服务器负载；只看产物是否静态、不依赖系统库，不把 musl 当语言或用户关注点。 |
| iOS | Windows 后，用 iOS ARM64 真机、SDK 与正式应用链接验证。默认发行 AOT；VM 能力仅按允许的发行配置选择，不默认开远程代码或 JIT。 |
| Android | Windows 后，用 Android ARM64 真机、NDK 与正式 APK/AAB 生命周期验证；AOT 优先，VM/更新与签名按实际方案另验。 |

- [ ] **P1** Target/ABI/对象格式/链接器/平台服务分别建模，能力显式查询，按目标认证；不要将 x64/ARM64 能发码等同 SDK 已支持。IR 不出版内部永久 ABI。当前不加第二后端，后续可在不改语言语义时换接目标适配器。
- [ ] **P2** 只预留游戏主机的 Target/Backend/SDK/Link/Capability 插槽。不接专有 SDK、不申请/接入开发机、不运行或发行主机版本，它不挡当前任务。Web/Wasm、小游戏、HarmonyOS 和其它 OS 不列入当前实现/测试/发布；现有实验工具不扩展为承诺。
- [ ] **P3** 只对当前五类平台核对确有供应的执行和制品；其他 OS 或 CPU 的交叉产物不算运行证据。当前 Windows 闭合前不运行跨平台矩阵。

## 3. 热重载不是发行热更新

| 剖面 | 规则 |
|---|---|
| dev | 开发期可启用代码/Schema 热换、验证器和调试；注重保留游戏状态，不无故重启。 |
| release-native | 默认原生 AOT；可以在构建期移除 JIT、开发调试服务、监听和远程代码装载。 |
| release-hybrid | 仅当目标、签名、官方当期政策和实际应用审核允许，才启用 AOT + 内嵌 VM 的有界业务更新；不作默认合规承诺。 |
| release-content | 只更新资源、配置与数值；版本、签名、验证、回滚单列，不把内容通道偷变成代码执行。 |

- [x] **H0** 当前 Windows 的活动会话、真实 Demo3D 跨进程存档与隔离候选热交接是已证原型；新 WNGR1 格式跨进程复现，不等于旧格式、同 VM 函数换代或消费者发行。
- [ ] **H1** 函数级版本派发、Schema 和字段迁移、在途帧和代际回收、宿主副作用隔离、原子提交。候选必须先通过类型、版本、权限和真实行为校验；失败旧会话继续。只保护明确发布过的公开 ABI/Schema，不兼容旧内部类型时直接拒绝并保持活态。
- [ ] **H2** UI/布局/动效、资产/Shader、配置/场景和服务器连接/房间的热换属于后续消费层。每类先做独立隔离验证、不整包重建的证明和权限清理；不把产品热重载进度当 Wang 语言完成率。
- [ ] **H3** 发布前为当前目标剖面实测 package 裁切、签名、快照/回放与正规更新策略；不凭“解释器存在”推导任意移动端远程更新可用。

## 4. 数据、性能、GPU 与可观测性

- [ ] **D1** 无隐分配的布局/借用/连续泛型/值类型、SIMD128、Arena/Pool、严格确定性；接口和运行证据分别验。设固定项目 10,000 帧重放、10 万实体/1 万次更新热负载，p99 与确定性从真实基线测。
- [ ] **D2** 真实工程设计目标：普通函数热改 p95 ≤50 ms，UI/配置热改 p95 ≤100 ms，热换主线程额外耗时 p99 ≤0.5 ms，百万行项目普通增量 ≤1 秒。受 NoAlloc 约束的热路径堆分配 0；不以没有追踪式 GC 推断析构/锁/调度没有尾延迟。
- [ ] **D3** 长期隔离压力目标：100,000 次热更无状态损坏，168 小时服务器长稳，并记录固定工具链/硬件/输入和原始时钟。此处不增加每次 Windows 稳定回归次数。
- [ ] **D4** GPU 是 BlackEngine 层：RHI、Render Graph、Resource lifetime/barrier、实例化、Compute、能力协商；复用经验证的 shader 工具。图形路径各平台实际验证再承诺，不要求功能完全同构，也不以开发自研 GPU 语言挡住 Wang。

## 5. 里程碑与排除

| 里程碑 | 关门条件 |
|---|---|
| [ ] M0 Wang 语言先闭合 | PLAN §2 的基础契约和 L0–L2；Windows 实机，唯一语义、内存和构建链。 |
| [ ] M1 五平台语言交付 | 先 Windows 后 macOS/Linux/iOS/Android，真实 CLI/SDK、代码生成、链接和设备执行。 |
| [ ] M2 真消费与日常开发 | 正式编辑器/游戏/服务器真实工作流，语义、资源、可观察热换与回滚，实际窗口、安装与升级。 |
| [ ] M3 发行与持续上线 | 支持版本、合法分发、签名和回滚，升版和压力有证，按 PLAN 单独授权。 |

非前置：JIT 达标、第二后端、自研通用链接器/GPU 语言、编译器自举、控制台 SDK 对接、其它 OS/Web 发行、全部引擎工具完成、支持旧导出器和未承诺历史格式。语言优先不等于忽视证据：真实应用用于暴露和复核语言缺失，在语言工作前不排额外产品功能。

## Foshan W75：六车道定向生产前证据

- 同一 Windows x64 CLI 来自 `a8642a0fee`；实际完整 Cargo 编译退出 0 且双 EOF，所属的一个残留子进程由专属 Job 强制回收到零。随后独立暖缓存确认全部已产出单位命中、自然归零，无重编，CLI、宿主和依赖字节未变。聚合依赖文件只更新时间；另行保留原编译和暖确认两份原始回执。正式发行、MSI 实装、整仓测试和跨平台不在本批。
- 源码、无源码 ABI 2 和真实 Win64 PE：无符号所有权 32 B，泛型扩展 6 B，SIMD 图集 95 B，计时续体 28 B，CSV 432 B。每组只跑有限样本，过程分开留证。CSV 原始 wrapper 因 native 元数据大小写在成功链接后停止；未重链接，实际 PE 仅首次运行一次并验证原产物哈希。
- 独立归档诊断恰好五种 CLI 情况；不执行归档或钩子，不写入。泛型检查器 2/2，SIMD 检查器 3/3 与原生结构 1/1。计时续体保留原 1/3 实际首败；仅复验修正的两项，均通过，实际单 worker 的挂起与清理已证。11 个严格规格检查只覆盖本轮六个变化与五个对应规范。保留原定向编译的 Rust 测试资格名错误、后续 test-only 修复和本机 MSVC 子进程清理记录。未把任一局部结果计入 25 项完整契约勾选。

### W87 · Foshan / Windows x64

[W87 本机证据](docs/windows-w87-validation.md)：受检通道缺值、普通 Join 等待持有、只读泛型局部类型、分支 Result 清理、归档接口与实际 Rust 宿主回滚后恢复。只针对 Windows x64 改动路径，未作正式 Windows 或跨平台签收。

### W88 · Foshan / Windows x64

[W88 本机证据](docs/windows-w88-validation.md)：七项定向 Rust、借用值三路执行、真实同版本不重启与换版恢复、原生产物新目录发布和两份新增规范。范围为 Windows x64 受影响路径，未经正式 Windows 或跨平台签收。

### W89 · Foshan / Windows x64

[W89 本机证据](docs/windows-w89-validation.md)：普通 i64 通道等待转发、受检 uint64 宽值的三路执行、本地包图跨目录稳定标识。五项定向 Rust 和唯一新增规范通过；不作全量、Windows 正式或跨平台签收。

### W90 · Foshan / Windows x64

[W90 本机证据](docs/windows-w90-validation.md)：Rust 宿主协作式退出并排空已接受任务、普通源代码 VM 空通道关闭唤醒；保存真实通过的两个测试及外层展示门禁未观察到诊断的原始记录。未作正式 Windows 或跨平台签收。

### W91 · Foshan / Windows x64

[W91 本机证据](docs/windows-w91-validation.md)：受检 Float32 点积结果与 `dot_bits` 兼容；三项 Rust、单项严校、三路 76 字节与旧示例 Win64 的 155 字节通过。保留夹具首个源码拒绝，不宣称正式 Windows 签收。

### W92 · Foshan / Windows x64

[W92 本机证据](docs/windows-w92-validation.md)：默认 Win64 标量 while 的共享 CFG 正负例、三路同输出，以及普通任务私有参数和撤销计划。记录首轮未定宽测试实参失败及仅受影响项的复验；不作正式 Windows 或跨平台签收。

### W93 · Foshan / Windows x64

[W93 本机证据](docs/windows-w93-validation.md)：仅重建 Types，实际 Win64 PE 改用 CRT `log`，与源码／源码缺席的冷 ABI2 九个数值完全一致；保留真实旧版差异。不作正式 Windows 或跨平台签收。

### W94 · Foshan / Windows x64

[W94 本机证据](docs/windows-w94-validation.md)：普通整型列表的受检局部增长、别名、参数求值顺序与释放；五项 Rust、三路 15 字节对照、独立原生退出存活 0。实际首次构建缓存失败及相关门禁拒绝独立保留；不作正式 Windows 签收。

### W95 · Foshan / Windows x64

[W95 本机证据](docs/windows-w95-validation.md)：全局 `ptr` 显式初始化与四路浮点窗口分别实现源码、冷 ABI2 与独立 Win64 PE 一致；实际保留先前编译遗漏和不合法夹具的失败，只修复并补验受影响路径。未做全量、安装或跨平台签收。

### W96 · Foshan / Windows x64

[W96 本机证据](docs/windows-w96-validation.md)：正常退出回收 worker、Win64 定时服务退役与三代夹具、ABI2 CLI 能力上限，以及二进制 PNG 原子替换三路实测。五项定向 Rust 通过；保留合法侧车的首次门禁停点与 R20 首次规范失败。没有 Windows 全量、长稳、MSI 或跨平台签收。

### W97 · Foshan / Windows x64

[W97 本机证据](docs/windows-w97-validation.md)：受检普通任务的直接辅助函数失败回传，核对关联／非关联终态、后续实参与已初始化所有者清理。三项 Rust 及三路应用通过，保留两处外层门禁失败，没有重新执行同一阶段。未新增整项契约或正式 Windows 签收。

### W98 · Foshan / Windows x64

[W98 本机证据](docs/windows-w98-validation.md)：普通 Win64 worker 的逻辑终态与物理线程退役分开；实际私有夹具核对原始线程等待、关闭与脱离记录释放。Windows 文件锁在三个独立入口证实跨进程互斥／不截断；同时核对文件身份和写入时间。保留本机两份原生对象的首次编译拒绝及外层停点，不重复健康阶段。未正式签收 Windows 或其他平台。

### W99 · Foshan / Windows x64

[W99 本机证据](docs/windows-w99-validation.md)：默认 Win64 可恢复任务 2/2，独立 C 链接与三代物理退休通过；关卡迁移源码、归档、独立 PE 的六次拒绝／发布和两次生成通过。离线 Rust 两项，保留首轮编译、真实产物及清理边界；没有 Windows 全量、72 小时长稳、MSI 或其他平台验收。

### W100 · Foshan / Windows x64

[W100 本机证据](docs/windows-w100-validation.md)：六项独立 Core 进程验证普通 Bool 挂起／单次交付和私有 i32 成功发布；五组 Windows Wang 测试清单检查实测输入上限、拒绝和 UTF-8。严格规范通过；未开放类型化任务或签收整平台。

### W101 · Foshan / Windows x64

[W101 本机证据](docs/windows-w101-validation.md)：泛型浮点精度与有界 UTF-8 状态在源码、冷归档、独立 Win64 PE 三路实测。Windows 清单输入实测相同数据报表与时间，六项 Rust 定向及两条严格规范通过；没有平台签收。

### W102 · Foshan / Windows x64

[W102 本机证据](docs/windows-w102-validation.md)：真实 CLI 源／冷 ABI2 文本与严格 JSON 执行，以及两项热更新特殊浮点状态的定向行为检查。未开放类型化任务，未签收整平台。

### W103 · Foshan / Windows x64

[W103 本机证据](docs/windows-w103-validation.md)：受限 Task<int32> 源码 VM 真实任务结果、匹配等待和拒绝，确认真实 CLI 冷包／原生构建明确拒绝且无产物。六项定向以及一项严格规范通过；没有整项异步、ABI 或 Windows 签收。

### W104 · Foshan / Windows x64

[W104 本机证据](docs/windows-w104-validation.md)：实际原生 PE 类型化 int32 成功与 worker 失败、ABI2 重开及拒绝授权、私有线程句柄回收与超时。普通启动实物相比 W103 未变；未运行整仓或签收整个平台。

### W105 · Foshan / Windows x64

[W105 本机证据](docs/windows-w105-validation.md)：实际 CLI 冷包 v2 脱离源码运行，v1 普通冷包保持；有符号 Int32 的四个独立原生 PE 回绕与 VM 一致。十二项局部检查；未签收整个平台。

### W106 · Foshan / Windows x64

[W106 本机证据](docs/windows-w106-validation.md)：实际原生 PE 返回观察到的有符号 Int32 任务值，五种不受支持的构建拒绝；实际冷包被拒绝替换时保留原归档和 sidecar，原包在无源目录返回结构化 worker 失败。三项定向夹具和一项严格规范通过；未签收整个平台。

### W107 · Foshan / Windows x64

[W107 本机证据](docs/windows-w107-validation.md)：冷包结构化诊断、条件括号恢复、借用快照、依赖声明和纯 Wang PNG。九项 Rust、两项 Wang、两项严格规范最终通过；保留初始夹具失败与单文件输出分类误报。未签收整个平台。

### W108 · Foshan / Windows x64

[W108 本机证据](docs/windows-w108-validation.md)：Win64 普通回收故障防护私有探针及真实 CLI／原生 PE 对拍，冷初始化回调、Arena 弱槽、编辑器代理对和 PCM 转码的定向检查。未签收整个平台。

### W109 · Foshan / Windows x64

[W109 本机证据](docs/windows-w109-validation.md)：有界 zlib 与显式压缩 PNG、旧模块权限、原生字符串临时值和 ArenaRef 热重载的局部验证。保留原始失败及引入的仅夹具修订；未签收平台。

### W110 · Foshan / Windows x64

[W110 本机证据](docs/windows-w110-validation.md)：真实源码和独立 PE 取消正反对拍、Win64 CLIF 可恢复失败清理、显式 VM 随机种子与热重载失败回滚。五项定向通过，未签收平台。

### W111 · Foshan / Windows x64

[W111 本机证据](docs/windows-w111-validation.md)：有界任务快照、受检整数转布尔值、编辑器构造器名称边界。八项不同局部用例最终通过，保留初始错误和仅相关重验，不代表平台签收。

### W112 · Foshan / Windows x64

[W112 本机证据](docs/windows-w112-validation.md)：CSV、C ABI、编辑器命名边界和 Win64 线程让步。保留首次真实原生访问违规和精确修复的结构／源码与独立 PE 对拍。未签收平台。

### W113 · Foshan / Windows x64

[W113 本机证据](docs/windows-w113-validation.md)：原生查询失败清理、局部 ArenaRef 再赋值与有界 PCM16 WAV 降采样；三项 Rust、三项 Wang 和严格规范通过。未签收平台。

### W114 · Foshan / Windows x64

[W114 本机证据](docs/windows-w114-validation.md)：普通 Task 捕获 float32／float64 的真实源码和独立无插件 PE 一致，另有浮点擦除及编辑器匹配重命名局部用例。未签收平台。

### W115 · Foshan / Windows x64

[W115 本机证据](docs/windows-w115-validation.md)：显式 Float64 转换、VM 动态断言与 Win64 不支持擦除的明确拒绝，以及根仍开放时 Channel 的队列提交取消。三项检查最终通过，未签收平台。

### W116 · Foshan / Windows x64

[W116 本机证据](docs/windows-w116-validation.md)：纯 Wang JSON Wire 与目录齐套、普通任务模块取消源码和独立 PE 对拍、编辑器直接调用身份。五项 Rust、四项 Wang 和严格规范通过；未签收平台或 27 个二方库。

### W117 · Foshan / Windows x64

[W117 本机证据](docs/windows-w117-validation.md)：缺失 C ABI 结果槽拒绝分派、受检负字面量范围，以及 Wang 工具保真计算基点。六项定向用例、独立 CLI 示例和严格规范通过；未签收平台。

### W118 · Foshan / Windows x64

[W118 本机证据](docs/windows-w118-validation.md)：完整普通枚举判别值对拍、Option 原生所有权、VM List 快照和 Match 成员导航。七项定向检查及实际独立 PE 对拍通过；未签收平台。
