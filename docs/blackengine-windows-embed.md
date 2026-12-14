# BlackEngine Windows：先迁移 Wang 调用边界

截至本次 Windows x64 验证，BlackEngine 的 `tools/windows/build.ps1` 仍执行 `build-cpp --emit-cpp`，并让 `emit-host.ps1` / `emit-game.ps1` 向同一个生成翻译单元追加平台宿主和运行时胶合。仅换成 `wang build-bin` 不会生成它需要的声明、对象或可追加的源码。旧脚本目前不适用于当前工具链；[消费方须改用正式接口](aot.md#consumers)，不把旧工具作为新架构依赖。

## 已通过：真实基础 player 源码 → Wang Embed ABI

| 现有调用 | Windows 宿主的公开 ABI 调用 |
|---|---|
| `windows_init()` 的 `WValue.obj` | 对归档入口调用 Wang 源级名字 `windows_init`，取 `wang_embed_result_handle`；从 `wang_embed_value_get_key` 读出 `color`，结束后释放句柄。 |
| `windows_update(state, data, missing)` | 同引擎内把 class 结果作为 `WANG_KIND_HANDLE` 回传，输入走带长度 UTF-8 和布尔值；验证合法 RGB24 写入、非法值保留、缺失重置。 |
| `windows_step(...8 个 int64)` / `windows_angle(ms)` | 按值传递有符号 64 位输入，分别读打包后的 int64 与 float64；输入期限、事件与未消费 tick 的编码保持不变。 |
| `windows_geometry()` 的 `WValue.arr` | 获取结果句柄、先校验长度，再通过索引逐项读取有限的 float64，复制进宿主自有的 float32 数组并释放。实测基准场景 1077 个数值；这里没有窗口、GPU 或每帧零拷贝承诺。 |
| 拒绝损坏的安装候选 | 同一引擎调用 `wang_embed_hot_reload`，损坏归档被拒绝后，旧代码和原持有的 class 句柄仍可更新。旧冒烟脚本的成功 DLL 换代与快照迁移不是此结果。 |

验证脚本读取另一个仓库的实际 `src/windows_player.wang` 及其依赖，不提交或替换消费者源码。Windows x64 MSVC 开发者 PowerShell：

```powershell
cargo build --locked -p wang-cli -p wang-embed
pwsh -NoProfile -File tests/blackengine-windows-embed.ps1 -BlackEngine <已授权的本机检出目录>
```

脚本只把 `.wanglib`、独立探针 EXE 和匹配的 Wang DLL 写入 Wang 的 `target`。探针 C++17 自行编译，仅使用 [Wang Embed C ABI](embedding.md)，不生成 C++、不调用后端私有符号。这是**原生宿主中的 VM**，不是 BlackEngine 原生 AOT 或完整 player。

## 已通过：真实 Demo3D 模板的 68 浮点帧

同一命令追加 `-Gameplay`，从 BlackEngine 目录读取模板声明，用 `git archive` 读取本机已锁定的 Demo3D 源码，在隔离目录执行原 `stage-game.ps1 -GameplayOnly`。同一个宿主按已声明的 `project_create/speed/frame` 调用，该工程版本的两个独立实例、24 tick 向右移动至 x=1.92、拾取只加 1 分、隐藏目标、重置与宿主已读取缓冲不被下一帧改写均通过。函数返回的 68 个值经长度、数值类型、有限性及范围检查后复制，不传回 VM 内部指针。

单次 NEKO233 样本，预热 16 帧后记录 128 次传输：现有 ABI 的结果句柄、长度、68 次标量读取、校验转换、释放合计 p50 / p95 / max 为 **17.7 / 21.9 / 666.2 µs**。p95 约为 16.67 ms 帧预算的 0.13%。测量不含 Wang 模拟、渲染或整个程序的帧成本；不是稳定性门禁。针对这个定长帧暂不需要新 ABI，较大的可变精灵/粒子数据另测。

## 已通过：原有 WGL 呈现器的隐藏窗口 GPU 回读

在上面的 `-Gameplay` 命令追加 `-Wgl`。探针不复制或仿造呈现器：直接调用该 BlackEngine 检出的 `emit-wgl.ps1` 及其原始 Android GLSL 输入，让原 `BeWGL` 完成硬件上下文、网格/纹理上传、shader 绘制、BGRA 回读和交换缓冲。使用基础场景真实 geometry，以及真实 Demo3D 的 68 浮点姿态中的镜头轨道；不生成或替换游戏几何。可用性以设备和 WGL 驱动为准，不回退软件呈现。隐藏 Win32 窗口不展示，不启动控制台，不访问桌面内容，不装包或写用户日志。

NEKO233，RTX 5070 Ti / OpenGL 4.6。192×192 实际 GPU 帧，96 个顶点，16,098 个像素不是清屏色；Demo3D 轨道输入后 5,153 个像素改变，重置后整帧 BGRA 回到初始值。这证明真实 Wang 数据贯通原来的 WGL 呈现边界；**不**证明原 Windows player 脚本、完整项目资源、D3D12、可见交互、打包或安装已迁移。

## 已通过：带真实项目资源的独立 Windows Embed 玩家

`pwsh -NoProfile -File tests/blackengine-windows-embed.ps1 -BlackEngine <已授权的本机检出目录> -CookedPlayer` 从 BlackEngine 原始 gameplay graph 的默认组调用原 `cook-scene.ps1`、`cook-texture.ps1` 及现有配对校验。用 MSVC 生成独立 GUI EXE，把原 10 模块模板玩法归档、实际 BE2（21,678 三角，actor 0–4）以及真实双层 BTX2（8×8×2）链接为 PE RCDATA。成品在仅含 `BlackEngineEmbedPlayer.exe` 与 `wang_embed.dll` 的隔离目录运行，无命令行资源路径、外部缓存、模板源码、生成的 Wang C++ 或已安装播放器。

原版键盘映射接收仅投递给自己的隐藏 HWND 的右键、空格、R；原版 WGL 回读实际 320×320 像素。24 tick 后角色 x=1.92，走动改变 1,815 个像素；拾取计 1 分且隐藏目标姿态，改变 1,116 个像素；重置后 BGRA 与初始画面完全一致，程序正常退出。这是有界桌面 GPU 原型，不是运行已有 BlackEngine player、可见窗口操作、完整输入设备覆盖、音频、发行、更新或安装验收。产物仍是**本机 Windows 原生宿主 + Wang VM**。

## 已通过：同一真实资源玩家的 D3D12 硬件回读

上面的 `-CookedPlayer` 再加 `-D3D12`（Windows SDK x64 `fxc.exe` 在 PATH），改用 BlackEngine 原 `emit-hlsl.ps1` 编译 DXBC，按原资源 305/306 嵌入，并使用原 `emit-d3d12.ps1` 与 `emit-recovery.ps1`。不改 shader，不用 WARP 或 WGL 回退；不加参数时 WGL 仍为默认。仍从只含 EXE 与 DLL 的隔离目录运行，场景、贴图、输入映射、Wang 玩法及其 68 浮点帧都不改。

NEKO233 / RTX 5070 Ti / FL 12_0：320×320 隐藏回读，走动与拾取分别改变 1,815 和 1,116 个像素，复位后 D3D12 自身的 BGRA 基准逐字节一致，6 次 `Present` 返回 `S_OK`，退出 0。隐藏窗口的交换返回不代表可见呈现。没有比较两后端整帧字节，也未注入设备移除、验证恢复或覆盖后处理/粒子等可选分支。

## 已通过：锁定 Demo2D 模板的动态精灵批次

`pwsh -NoProfile -File tests/blackengine-windows-sprites.ps1 -BlackEngine <已授权的本机检出目录>` 从模板目录的本机 Git 锁定对象读取 Demo2D，而不是读取子模块当前工作树。运行原模板的 `prepare.ps1` / `prepare-hit.ps1` 和 `stage-game.ps1 -GameplayOnly`，用原 `sprites.wang.in` 提供 `project_sprites`，再把默认官方 sprites atlas 做成 512×512 BTX1。独立 EXE 从自己的 PE 资源装入玩法与图集，仍使用原 Embed API 和原 `emit-wgl.ps1 -Sprites` / 键盘映射，不访问独立消费者的 build 目录。

GPU 接收每实例 8 个值（中心 x/y、有符号宽度/高度、图集 tile、RGB24、opacity、角度）。先对实际序列验证数量、有限性与逐字段范围，再拷贝到宿主自有 float32 缓冲。NEKO233 的 RTX 5070 Ti 从隐藏 320×240 窗口回读：起始/右移/左移分别为 97/76/79 条真实实例，主角 x 从 64 到 82.4 再到 76.2667，真实左向元组使用负宽度并且批次包含分数 alpha；右移改变 51,558 个像素，左移改变 26,448 个，R 后批次数值一致、BGRA 逐字节恢复。没有制造非零角度或宣称吞吐；全屏实际玩家验收仍分开。

### 同一锁定精灵项目的 D3D12 硬件回读

给 `blackengine-windows-sprites.ps1` 加 `-D3D12`（本机 Windows SDK x64 `fxc.exe` 在 PATH）。原 `emit-hlsl.ps1 -Sprites` 生成真实 DXBC 305/306，原 `BeD3D12` 用两个 float4 的实例数据绘制官方图集。运行使用相同锁定的 Demo2D、真实键盘和 Embed 批次，不使用 WARP 或 WGL 回退。不加参数仍是 WGL。下面另有 `-D3D12 -Particles` 的组合回读。

NEKO233 / RTX 5070 Ti / FL 12_0 的 320×240 隐藏回读同样观察到 97/76/79 条实例及真实负宽度和分数 alpha。右移与左移改变 51,558/26,448 像素，R 后数值与 D3D12 自身 BGRA 基准完全恢复，4 次交换返回成功，进程退出 0。没有据此宣称可见呈现、WGL/D3D12 整帧等同、设备恢复或正式安装验证。

## 已通过：真实 Demo2D Canvas 粒子叠加

在 `tests/blackengine-windows-sprites.ps1` 的同一命令加 `-Particles`。私有工程配置采用原 BlackEngine Windows 粒子验证的默认值（seed 233、每批 48、寿命 48 tick、间隔 24 tick、Canvas、FFB84D）。原 `stage-game.ps1` 导出 `project_vfx_*`，同一 Embed 引擎运行真实 `player_emitter.wang` / `vfx.wang`，不调用旧生成的 C++。探针读取实际每行 7 值并按原 Canvas 投影/裁剪转换为 WGL 已有的 8 值 billboard；WGL、shader、精灵背景和图集均沿用原实现。可用 `-BurstCount` 指定 16–128 的临时测试上限内的每批数量；下列证据仅来自默认 48。

NEKO233 / RTX 5070 Ti / 960×540 隐藏回读：tick 8/32/56 的活粒子 48/96/96，覆盖单批、重叠和旧粒子到期，原 Windows 验收的三个 hash 完全一致（2065112692 / 1725715469 / 1977179764）。与同一真实精灵层相比，粒子改变 1,823 / 1,764 / 1,894 个像素，并满足原颜色和首批位置包络；重新创建后重放首批得到同样批次和像素，撤空叠加后背景 BGRA 完全恢复。没有把这次 WGL 样本当成 World 粒子、BPK4 线上更新、热状态/存档、性能或正式播放器的证明。

### 同一真实 Canvas 发射器的 D3D12 硬件回读

加 `-D3D12 -Particles`，不改变模板、发射器、粒子数据或背景。原 `emit-hlsl.ps1 -Sprites -Particles` 编译真实 DXBC 305–308，原 D3D12 Canvas 管线在本机 FL 12_0 GPU 上直读 BGRA，没有 WARP 或 WGL 回退。

NEKO233 / RTX 5070 Ti，960×540 隐藏：tick 8/32/56 返回 48/96/96 条并重现三个原 Windows hash，实际差 1,823 / 1,764 / 1,894 个像素。验证了色域、首批位置、重放和空叠加退回原背景；10 次交换返回成功，退出 0。仅证明 D3D12 的 Canvas 背景与叠加通路，不宣称跨后端逐像素等同、World、非默认粒子性能或正式发行。

## 已通过：锁定 Demo3D 状态的显式跨进程快照

`pwsh -NoProfile -File tests/blackengine-windows-snapshot.ps1 -BlackEngine <已授权的本机检出目录>` 用真实 Demo3D 模板和原 gameplay staging，追加测试专用的 Wang 记录适配器。记录仍用既有 [WNGR V1 C API](portable-records.md)，项目 schema 版本为 1、身份包含两个完整的已核对 Git ID。存精确的 binary64 时间、镜头、朝向、位置、闪光，另存速度、得分和三枚目标的拾取状态；静态目标坐标在写入时检查，在读入时从锁定模板重建，帧缓冲是派生数据。整个恢复在一个独立的新 Session 中完成，不靠旧对象图、反射或字符串编码浮点数。

Windows 写者真实走动至 x=1.92、拾取计 1 分、设置速度 3 后写出 294 字节。独立读者重新创建 Session、释放临时记录后再保存得到相同字节，随后 6 帧各 68 个 binary64 数值逐位相等。截断、未来版本、不同项目身份、结构合法但非法速度四项分别拒绝，原 Session 位值保持；成功恢复后该原 Session 也不与新一代共用状态。这里只使用为测试新建的状态，没有读取私有存档。**非 BES1**，不承诺通用图序列化、线上迁移、认证或故障后原子落盘。

## 已通过：同一进程内先验证候选，再切换真实代码和会话

给快照脚本加 `-Handoff`。在同一个 Windows 进程里，串行宿主持有当前已安装的引擎与 Session；候选使用**另一个** Embed VM 冷装新归档，导入显式 WNGR 记录，重建会话并释放记录句柄。只有候选重新保存的字节和实际 68 值零 tick 帧都与旧版相同，才替换整组引擎 / Session 所有权并回收旧代。句柄不跨 VM；这不是对活跃栈或同一 VM 的热替换。

测试用 v2 只在独立暂存的项目入口反转右轨道输入。截断归档、真实已检查但改了 schema ID 的新归档，以及 schema 合法但恢复时把 x 偏移 0.25 的真实候选，均不会动旧 Session；旧版随后还能推进一帧。正式提交 v2 后 x=1.92、得分 1、隐藏目标与速度原样保留；同一输入的轨道方向由 +0.16 变为 -0.16，所有 68 个 binary64 值与独立 v1 的反方向实跑结果一致。此证据只适用于可信的私有样例与串行宿主，不承诺候选任意外部 I/O 回滚、签名/更新协议、生产 BPK4/BES1 或真实玩家部署。

## 接下来需要消费者仓库一起改的边界

- 正式接口应由工程声明名称、签名和版本，替换 `Select-String` 搜索 `fn_m0__*` 判断功能/配置的做法。C ABI 的运行时函数查找不替代公开签名和工程能力验证。
- `BEGameCreate/Destroy/Speed/Frame` 可以分别映射到 Wang 函数、同引擎句柄与独立释放。定长 frame 与一个真实 Demo2D 模板的 sprites 八元组已实测；2D Canvas 粒子已实测 Windows WGL 与 D3D12，World、其他平台粒子和 duo 仍缺证据。不能把小型帧的逐项读取耗时外推到大的精灵、粒子批次。先验证真实工程输入行为，再根据测量决定是否为大批量数据增加有界缓冲拷贝。
- `BEGameSnapshot/Restore` 是消费者自身的 BES1/配置/哈希协议。原 BES1 还编码嵌套对象、List 与回引用，并验证接收端 class 字段类型、profile、schema 和校验尾部；不能把这些约束省略成标量记录。Embed 句柄不是保存格式，也不保证成功替换后旧对象自行迁移。必须由消费者明确选择热状态来源、保留已有快照兼容承诺并验证成功换代与失败回退；不能把 Wang 的可移植标量记录直接当 BES1。
- 在单独授权的 BlackEngine 工作树修改 `tools/windows/build.ps1`：去掉 `build-cpp --emit-cpp` 及生成符号探测，改为产出 `.wanglib`、独立编译宿主、嵌入明确的资源并携带匹配 DLL。迁移 `emit-host.ps1` 的状态、override、时钟及场景调用，`tools/emit-game.ps1` 的 frame 与可选入口；复用已验证的 WGL/键盘生成器。
- 发布与开发预览要分开：`tools/build-reload.ps1`、`tools/windows/emit-game-loader.ps1` 与 `tools/game-snapshot.ps1` 还绑定旧 DLL 所有权和 BES1。`tools/emit-particles.ps1` 和 `tools/windows/emit-sync-session.ps1` 也依赖旧生成值；Canvas 测试只替换了通过句柄读取粒子列表的胶合，没有改消费者的世界投影、更新和同步实现。正式 MSI 必须验证 EXE/DLL 同版本的安装、升级、卸载、资源与签名；旧快照必须原样读写或提供经过验证的正式迁移。
- 现有 player 的资源打包、WGL/D3D12 接入、可见窗口生命周期、签名验证、实际 EXE/MSI 与真实游戏回放仍归 BlackEngine。这个原型不替代它们，也不验证 Hub、Editor、其他平台或移动设备。
