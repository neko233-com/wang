# WK1：私有生成根 → 定时器 → 捕获 Join，Win64 实测回执

2026-12-15，Foshan Windows x64。**只证明下面这个独立测试映像**。
源码 `cfb3f9dcbe8910b2b6f39b06f937d158f79be0db`，树
`f233eddf1c92047b17186a0cd664d97b60ef3651`，直接父
`05d84f235b02a0fffaf051a888d79bd5f0c92820`。本回执不改变之前
[FS 登记](fs-entry-v2.md) 和 [计时器交接](deadline-owner.md) 对普通入口的限制。

## 实际执行和判据

- 输入 `crates/wang-aot/tests/fixtures/windows_wk1_generated.wang.txt`：
  `main` 先取 `Task.AfterMs(10)` 的真实 Task，再以这个局部句柄为唯一捕获
  `Task.LaunchResumable(observe, timer)`。只有 `await target.Join()`
  返回真才打印整数。未在 Wang 增设宿主调用、用户指针或授权参数。
- 测试专用 `linker::wk1_generated` 用原检查器和原 resume thunk 生成器。
  该次投影是 `m0::main → m0::observe`，timer/launch 为 9/13，操作数 ID
  `[12,16,17,0,1,3,4,5,8]`，不是按函数名或输出授信。身份测试拒绝对换
  两个调用 ID、拒绝额外的生产者；改名和改打印值仍能通过形状检查。
- 私有 `mainCRTStartup` 唯一持有栈上授权。它先用空授权和另一个真实站点
  调用定时器入口，要求两次拒绝且登记表、服务与计数均未变化，再直调
  `wang_wk1_main_v2`。定时器和等待者在同一图锁下**各自**完成身份核对和
  登记；服务以持久目标及代次认领，接收器不借用根栈。排空前撤销根授权。
- 只有真实目标和等待者均成功、任务注册链和工作者序号符合预期、
  pending/live/等待链与 V2 托管归零、服务代次匹配且已退至空闲、
  无留置批次或已记错误，私有进程才允许退出 0。内部 4s 预算用尽是失败。
  这些是结合本次退出码和入口代码得出的判据，不是逐事件跟踪。
- 只运行一次 `generated.exe`，无参数，独立空工作目录，无 Wang/编译选项。
  进程 PID 91288 在暂停时核实已在专属 Job 内且 Active=1，随后恢复；
  15s 上限内 88ms 退出 0，94ms 双 EOF，99ms 已回收、Active=0，
  未触发 Stop 或超时，目录仍空。stdout 直接从原始管道读得三字节
  `34 32 0A`，stderr 0 字节。运行后复核 PE 摘要未变。

## 构建与来源

所有阶段均在首次执行前加入各自独立的 Windows Job；没有重跑任一阶段。
除特别标出的 C 编译辅助成员，均自然 Active=0；所有根进程已回收、双流 EOF。

| 阶段 | PID | 根进程退出耗时 | 实际结果 |
| --- | ---: | ---: | --- |
| 单次 Cargo `test --locked --offline -j2 -p wang-aot --lib --no-run --message-format=json-render-diagnostics` | 73000 | 180933ms | 0；独立目标，debug=0，未设置 Wang 试验选项 |
| `wk1_root_v2_requires_checked_site_identity` | 121320 | 1088ms | 1 通过、90 过滤 |
| `emit_wk1_generated_v2` | 56864 | 81ms | 明确选取 ignored，1 通过、90 过滤 |
| MSVC 14.44.35228.0 `cl /c` | 78720 | 896ms | 0；仅编 C，见下文 |
| 同版本 `ml64 /c` | 111580 | 51ms | 0；仅汇编原树 `src/chkstk.asm` |
| `self_link_wk1_generated_v2` | 38632 | 83ms | 明确选取 ignored，1 通过、90 过滤 |
| 私有 PE | 91288 | 88ms | 0，恰好 `42` 加 LF |

Cargo 的唯一新鲜测试 artifact 实际目录为
`debug/build/wang-aot/5582cceaffcbe411/out/`。外层脚本两次在首个测试前暂停：
先因产物不在预设的 `debug/deps` 目录而停，又因 .NET 父目录没有 provider 扩展属性而停。
按原始 Cargo JSON、绝对路径、DirectoryInfo 祖先、非重解析点、exe 与同名
`.d` 核对后，三个精确 Rust 测试均使用同一二进制，没有再调用 Cargo。

C 投影锁定原始片段来源，未包括旧启动器和旧调度路径。编译参数
`/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING=1 /DWANG_PRIVATE_WK1_GENERATED_ROOT_V2=1 /c wk1.c /Fowk1.obj`。
编译根退出 0、双 EOF 后，1.8s 宽限结束仍有一个身份未知的本 Job 成员。
只对这个 Job 执行 Stop，2764ms 内归零。**这不是编译 Job 自然退出**。
严守卫在汇编前暂停，清场后拒写打开原 C 对象、两次读取一致；汇编时持有原件，
前后长度 155721 字节、时间戳和哈希不变。未重编 C。汇编参数
`/nologo /c /Fochkstk.obj <同源 chkstk.asm>`。自链接只向该测试进程传入
三个 `WK1_{ENTRY,RUNTIME,STACK}_SHA256` 校验值，未安装对象或使用发布的 FS 对象。

### 映像核对

- AMD64：入口 COFF 1 节、8 重定位；私有 C 585 节、2094 重定位；
  栈桩 3 节、0 重定位，定义 `__chkstk`、`_chkstk`。C 对象不引用该栈桩，
  也无安全 cookie 或旧任务符号。C 的未定义项包含 22 个 Win32 名、
  4 个真实生成入口辅助符号及链接器已有的 memcpy/memset 内建项。
- PE32+ Console，49664 字节，7 节，入口 RVA `0x14f0`，实际导入仅
  `kernel32.dll` 的 20 项，无导出。比较未重定位字节并还原调用位置：
  入口到生成 main 的 RVA 为 4482，两处 thunk 目标同为 4205；生成 main 调用
  after/launch 指向 7280/10544，后者指向真实 Join 登记 22144。
  不能把对象层声明当作最终导入：例如 failure_check 仅声明、无调用重定位。

### SHA-256（原件与本机回执）

| 项 | SHA-256 |
| --- | --- |
| Wang 输入原件 | `3ADCF24B969AB94DFC0B513C50304B26314BA32BE6D892DE2F0A43A67224E0CF` |
| Rust 测试宿主 | `0B4FE7FCE6A723500759F6553E37E925118A1A6367E98881C5FC97A87A46BF8C` |
| 同名 .d | `5933A5A788141B618EADC3ABC46F998821A6E79F2E7B14F30FE14F42C84366F0` |
| wk1.c | `600403C670D2D1F0FB392964A6495390517B2F3882DF0DA358C0E7842B32936D` |
| entry.obj | `F13C9E4727949BEEF1390EB93DBDB5AAC27F3A1F231CFC7B063D93718FAACE5C` |
| wk1.obj | `DA6C415CCFB8F8B54C86FA05C7DA35260613F84934F4352C4C029BCE71B29F86` |
| chkstk.asm | `C58A91F3FE8C0FC901DB86482A827E9F3EBE6F3602FF179C6CCE11F7BD05BA60` |
| chkstk.obj | `D5FE66F2FEB43D02CF3E40FBB1A1B0BFE9A08BBECDDE0195006C5C5EDDE6F56A` |
| generated.exe | `FA99A99A902414162F68BECD61270ACB50042C9ECB81DE757857E3A5C88B031D` |
| phase1.json | `06886D33CC1EFF90F0266B97FE9DD0847C328DBF65496ABC45B723E2B87848F0` |
| cl.json | `30BC1AD5A3EE20A8CF4EEF4AC771FA2D5C068827AE1D9E5815F37EE2231A0417` |
| phase2.json | `619549F4EA24EB205F0CFF468CA7FBD1D8C84CF78FF0AE8B41C818DD00144ED4` |
| link.json | `49E6894DE2BD1A004D4E059388236C763F18DBF830CBA23A0B4316AF1E64DB45` |
| phase3.json（启动前） | `08B5C31AEA591947E96CFBBD8B4A53F348010C44C85BCF1492DF1E9640386C35` |
| pe.json | `E3A07CAA69FF09B09B1695BB011283FA6CDCAF0FB254EFDA029863A9266DFA96` |
| pe.out | `084C799CD551DD1D8D5C5F9A5D593B2E931F5E36122EE5C793C1D08A19839CC0` |
| pe.err | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |

## 未证明

这不是公开 CLI 或默认运行时的开关。没有证明 P01 一般异步、Hosted 线程池、
Case/V1 串行、嵌套工作者再启动、重入、通用任务图或跨平台行为。10ms 并不保证
先挂起再唤醒，可能登记时已经就绪。本次没有区分两种时序，也未触发任务取消、
失败传播、系统调用故障、超时或隔离债回收。接收器交还句柄和通知不等于操作系统
工作线程已独立 join；未单独观测内部线程信号，也没有证明内存归零或可安全复用进程。
