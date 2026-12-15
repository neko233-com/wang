# WK1：Win64 FS 同一翻译单元的编译边界（私有，未验）

`crates/wang-aot/tests/fixtures/windows_wk1_fs_compile.c` 仅供独立 MSVC
x64 **编译到 COFF**。不生成或执行程序，不替换资产，不是 WK1 或 W47 的运行证明。
不得从产品、构建脚本、打包或缓存清单引入该文件，也不得提供下述未定义符号。

## 冻结输入

- `3ad07736fba2df08068985e9cb23509bc8d9046a` 及之前的所有文件必须原样保留。
  该点的九个片段：types、api、decisions、graph、ready、FS、pool、ring、deadline。
  当前翻译单元使用其中七个，不纳入 pool 或新 deadline。
- 从 `7282573` → `7e9f86f` → `a668f5a` 继承 Turn、FS 实际接收器和 V2 预登记。
  只加 `4f077b2`（与 `ed8ee35` 同树）、`5510712` 和 `891139f` 的新增文件。
  合成源 `f479133c8126039e3f86a58e3d9369f99164416c`，树
  `2d580996848fe48a92bce3ac4376b0362313a054`。不合入 Hosted 引导或执行器变更。
- 只包含一次真实 `runtime.c`，取得实际 FS 记录、注册表、解码器和
  `task_terminal_fs.inc`。旧 `deadline_runtime_fs.inc` 已含队列和服务循环；
  **不能**再包含 `task_wk1_deadline.inc`。替换必须按[单服务交接](deadline-owner.md)
  独立验收，不能让两套循环同时拥有队列。

## 唯一后续编译组（尚未执行）

- [ ] 核准精确源码、冻结文件 blob、实盘字节及 MSVC x64 版本。使用独占且空的
  仓外目录、无 `CL` / `_CL_` 注入的环境，在预登记、有硬截止时间的 Job 中与
  Hosted **分开翻译**。仅编译本夹具；不要使用生产资产脚本或合并 chkstk。
  下列是待批准的参数，不是已有回执：

```powershell
# pwsh 7, x64 MSVC environment, repository root. $obj = new private .obj path.
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /c /showIncludes /DWANG_WK1_FS_COMPILE_ONLY=1 "/Fo$obj" crates/wang-aot/tests/fixtures/windows_wk1_fs_compile.c
if ($LASTEXITCODE -ne 0) { throw "FS boundary compile failed" }
dumpbin.exe /nologo /headers /symbols /relocations /directives $obj
if ($LASTEXITCODE -ne 0) { throw "FS COFF inspection failed" }
```

- [ ] 保存原始诊断、包含顺序、返回值、COFF SHA256、工具及归属回执，确认
  Job 活动进程归零。诊断不能被静默忽略。检查 AMD64、无默认 CRT 引入、无
  Hosted/私有专用角色及其导入；将其余未定义依赖与真实 FS 输入和对象逐项核对，
  特别区分裸对象的编译器栈探针与正式合并后的对象。不可推断 PE 的最终导入表。
- [ ] 验证 `wk1_fs_register/service/turn/custody` 及
  `wk1_fs_publish/exchange/close/pair/withdraw/reap` 十个带类型的数据根（每项均有
  `wk1_fs_` 前缀），并核对重定位确实到相应函数。不得将未引用声明当作实现。
  原 `mainCRTStartup` 在夹具内改名为 `wk1_fs_not_a_startup`；应用函数
  `wk1_fs_missing_program` 必须未定义，不能有可用的 `main` 或默认启动入口。
- [ ] 以下五项每项都必须是未定义外部符号，且有实际代码重定位，不能只见名字、
  链接器指令或注释。任何缺项、已有定义、类型冲突或新增意外引用都应停止并保留证据。
  夹具只把缺失的静态函数按原型转发到有意不提供的外部名称；`/include:` 额外
  强制保留 V2 阻塞点。禁止链接、提供替身或将成功编译解释为交接成功。

| 必须保持未定义的符号 | 启用前的真实处置（本夹具不实现） |
|---|---|
| `wk1_compile_requires_wk_run` | 旧裸 Work/ID 不具有本轮权利。普通初次 ready、取消及完成级联必须全部改走同一受证派发；不能把旧入口映射为已认证 turn。 |
| `wk1_compile_requires_wk_deadline_run` | 当前没有接入新服务。替换旧 reactor 后，证明启动、唯一摘取、取消、停止及真实 join。 |
| `wk1_compile_requires_wk_fs_hold_turn_v1` | 未 SPENT 的旧栈式入口没有预登记所有者。退役该路径或证明原始物理、图和资源责任都在返回前移交，不能重新关句柄。 |
| `wk1_compile_requires_wk_fs_hold_batch_v1` | SPENT 后旧 T/F 不再有效，不能由原栈形参反推所有者。保留原余批，禁止重放、伪造通知或静默丢弃。 |
| `wk1_compile_requires_wk_run_with_submit_v2` | 在同一调用核将受信的 `WkJoinSubmitV2` 透传到唯一普通 flush 提交点；FS 传 V2，Hosted 另证自身准备、消费与回收，不复制业务调用体。 |

## 即便 COFF 合格仍未关闭

- [ ] `wk_exec_return_locked(WkWork)` 仅有声明，无调用，不得补假成功。必须使用
  真实栈接收器、戳、TLS 读回和物理回执。普通拒绝与已接收后的故障分开，
  不得用旧 V1 或无戳调度器绕过 V2。
- [ ] V2 的 512 是暂定私有在途物理预算，不是并发或语言承诺。核实新旧交接
  及原始入口的 worker ID 不回绕；只有本轮物理归还与余批交清才可回收。
  未决项仍计费，首个隔离项在 G 内停止新接收，不取消已接收者。仍需唯一的
  故障处置及锁存复位所有者、drain 观察和 OS 退出证据；无重试或恢复保证。
- [ ] Channel 仅检查内部类型和调用边界。真实创建者、epoch 引用传播、最后借用
  归还、撤回和安全释放，以及关闭空读的对外错误路径均未获运行证明。没有
  Hosted、任务执行、定时器、跨平台或公开 ABI 结论。
