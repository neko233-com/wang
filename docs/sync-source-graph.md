# 同步入口：源码图与原生产物之间的边界

**私有设计样本，不是可用功能。** `ir::sync_source_graph` 仅在 `cfg(test)` 内编译。这里没有 AOT 资格接口、执行开关、公开 ABI、缓存格式或运行时行为变更。本次只运行 Rust 单元测试，对内存中的 Wang 源码作静态检查；原生入口未启用。

## 一份来源清单能证明什么

输入是一次成功检查、未被修改的同一 `CheckedProject`，不是外部元数据。借用它的 `FnDef`、表达式、类型和解析记录；没有持久化键，也不把同名函数或重检后相同的数字 ID 认作同一对象。限定单一自有文件、无全局或导入、无类型声明、最多 16 个私有同步自由函数，各至多 4 个参数；全部表达式 ID 最多 256，顶层表达式深度为 0，最多再嵌套 12 层。只接受不可变局部、直接调用和末尾 int32 返回；不按可达前缀截断死代码。参数和局部只涉及 int32、bool、Channel<int32> 和 CancellationToken。

从无参、无返回值的 Wang main 开始，根没有源码来边；每个其它声明必须有且仅有一个可定位到调用者及实参的直接调用点。遍历时对照限定函数键、签名及真实调用解析，检查嵌套实参和接收者。连同不求值的限定符和 callee，表达式 ID 必须恰好覆盖当前表一次。记录 Receive、Recv 和 ThrowIfCancelled 的所有者、调用与接收者，不按方法名猜测目标。未列入的内置操作、函数值、任务入口、外部调用、接口分派、共享被调体、递归、未知或未遍历的函数均无清单。缺清单仅意味着超出该研究子集，不是语言错误；有清单也不保证无阻塞、资源独占或执行安全。

## 仍然独立缺失的三重核验

1. **实际生成入口与对象。** 当前 `wang-aot/src/lib.rs` 的 `declare_functions` 可将源码私有函数声明为 Export，`emit_main` 另建进程入口。必须另证真实 standalone 镜像中，仅生成入口能直接进入整套专用 Local 函数，按实际 FuncId、签名、调用边和对象重定位逐项对应；没有地址外泄、插件、FFI、测试回调或其它可复用入口。保留原因、TLS、源码私有性都不能替代该证明。现有导出体与不具证据的 helper 不消费清单。
2. **来源与版本。** 初期不得复用旧对象。未来若引入 sidecar，须绑定实际目标、入口模式、经重检的源码和调用图、编译器及运行时协议版本、最终对象摘要，并与实际链接结果重新核对。sidecar 自述不授予权限；任一项缺失或错配都不得使用专用路径。冷归档重新检查，热重载、增量缓存和 worker 场景须独立审定。
3. **原子状态与错误回边。** 阻塞接收须由同一次持锁决策区分取到真实值（含 0）、闭空和继续等待，取消仍走真实任务检查；只有取到值时写有效载荷。禁止先看长度/关闭状态再推测旧接收结果。释放锁后才走经证明的错误和所有权清理边，覆盖所有调用层，不能把占位值传给后续表达式。令牌显式检查只观察标志，不能向无关任务注入取消。不得以退出进程代替工作任务或原生测试用例的清理。

已执行的源码检查见下。上述独立条件仍须以实际产物验证。源码图样例不能计作 VM、冷归档、Hosted 或独立 Win64 PE 的交付证明。

## Foshan / Windows x64：V2 与 W47 私有源码检查收据（2026-12-15）

**先编译失败，后 4/5，修正同一测试的期望后单项 1/1。** 未在最终版本整组重跑；这不是一次 5/5，也不计为公开语言或后端完成度。两个独立证明不互相授予权限：W47 的同步源码图从真实 `main` 开始；V2 不接受 `main`，也不会把 `@test` 伪装成它。

- 基线 `e800c0143cdb7a98129b41d69ad2346c8c8c0882` → V2 `fb76e542ce2afe993a66f9c28588e67bf69e130d` → 仅摘 W47 `ad9b9445363a96a4dce8cb721ca644c4e2c1d1f3` 得 `27d650ee6f333ff1ae3cec1fe80f149f28ca8e73`。`ir.rs` 只增测试模块声明，源码图与原设计文档的 blob 和摘入项相同。
- 仅 `wang-core --lib`，`WANG_P01_TYPED_ASYNC=1` 为唯一 Wang 开关，专用本机缓存，dev/test debug=0、增量关闭。前两次命令为 `cargo test --locked --offline -j2 -p wang-core --lib -- --include-ignored --test-threads=1 checker::serial_case::serial_case_witness_ ir::sync_source_graph::tests`。第三次仅把测试参数换成 `--exact --test-threads=1 ir::sync_source_graph::tests::edges_and_sites_belong_to_this_check_not_to_a_linked_entry`。
- 每次先把挂起的 Cargo 放入专属 Windows Job 并验证成员身份，再恢复执行。硬截止 600 秒；三次均无进程或管道超时且根进程均已回收。表中 active 是宽限后、最终清理前后的**本 Job** 进程数，前两次仅终止本次 Job 内的余项；末次自然归零。

| 私有源码 / 本机目录后缀 | Cargo PID / 退出码 / 毫秒 | active | 实际结果 |
|---|---|---|---|
| `b59e9cdd8201cd84399385333bd29775953558b5` / `v2w47-b59e9cd` | 58432 / 101 / 42098 | 1→0 | Windows 测试模块 `typed_graph/serial.rs:10` 缺嵌套 `include!`，没有启动单元测试或产生测试镜像。 |
| `0ff8e0a15b1287e8f36e4afc4e289618bcf14009` / `v2w47-0ff8e0a` | 41252 / 101 / 32628 | 1→0 | 两个 V2 证人、W47 限额及反例通过；W47 来源定位实得 `show(queue);`，期望漏了分号。4 通过、1 失败、206 被过滤。 |
| `ad835f659355f45e6a071593b78081f995508764` / `v2w47-ad835f6` | 38200 / 0 / 36254 | 0→0 | 仅重验失败的来源定位，1 通过、210 被过滤。 |

首轮前只对 W47 原反例 `async fn f() {} fn main() { f(); }` 区分阶段：开启时先要求检查器报告 `E_ASYNC_UNPROVEN`，不对不存在的项目取图；关闭时保留原图拒绝断言，本轮未跑关闭版。首轮后仅从已验证的 `4e423372045141dbc68e2cf1050e20b3c10ed608` 恢复测试专用 helper，和原 `a4099a32` 同一 blob `4bd524b686af7f897343541875026919915eb7aa`。静态扫描 176 个核心 Rust 文件及这个 helper，100 处 include 指向 68 个已跟踪输入，无缺件。末次只修正一项测试的三个直接语句范围：`show(queue);`、`observe(token);`、`t.ThrowIfCancelled();` 按 parser 的 Stmt::Expr 含分号；嵌套调用和 return 中的调用仍逐字比较、不含分号。没有改图实现或解析器。

### 已证与未证

V2 的单文件证人要求完整排序的裸 `@test` 选择、唯一非空同步无参私有根，其余测试为空；根只建一条新的 `Channel<int32>` 和绑定一次直接启动。对真实解析、类型与全表入边、原始语句和缓存 IR、一个 Unit 启动和两个顺序 int32 子站重证，记录两站的 12 个表达式身份。普通入口仍拒绝同源测试；缺选、倒序与经过别名传递均无证书。返回值只含本次检查的数据，不是可运行的项目。没有测试未受证源码的运行行为。

此处的「不逃逸」只指词法使用。真实 V2 仍要独立验证最终选择表、生成入口/回调与链接身份，按每次实际投递绑定任务和通道借用期，在正常、错误、取消和容量拒绝时均完成清理再进入下一项。未生成或运行 Wang 程序、未测 VM、冷包、CLI、AOT、原生测试或默认关闭状态；没有 Local 特权、通道租约、实际父子任务或执行许可。

### 实测输入与日志摘要

以下均为 SHA-256；源码路径相对 `crates/wang-core`（锁文件在仓库根）。冻结夹具按 Git LF 原件 1130 字节核对。保存的是 Rust 单测镜像 `wang_core-c53bca1528693136.exe` 及同名 `.d`，不是 Wang 应用。两个依赖文件均含证人源码、调用图、嵌套 helper、夹具和 opt-in。

```text
Cargo.lock                           525C4FB24083829957865C8E8CAF0554C984AEC8D294F45CC662A83F607FC8D6
src/checker.rs                       5A58CDCD430994746F49B9AFEE7A8D86C52EB0D2BF730CD7ECDF7CEC00DE309F
src/checker/serial_case.rs           51AE5D6F6B551CC2B6F001725C71F5629B5C2BE5ABAE2675C830CA9589A22206
src/checker/typed_async.rs           9E5A37DE91AF373963D1D87B0223CF0EC033F0F1B4943EA8DFAA69DD374F3A00
src/ir.rs                            EB3E58D51203AAB811A9186B37430662C777BA34CFCFA0011968AF742631921D
src/ir/sync_source_graph.rs 0ff8e0a  CF4FFCE1E28508978EC69DEAA47B5F6975E19FED93F15853BF9D018EA58AB572
src/ir/sync_source_graph.rs ad835f6  1D11884C4953E9BCDC9527B7829C44AA54C0303E7EF1409FB21B575D917B9B35
tests/support/typed_async_serial.wang.txt  F435BA28357E85791A816FCC0BD73FB88616DDC005DDD0F1A00F8528B4FA9D4D
tests/support/typed_async_serial_cases.rs  FF546773C8994526FD4FCD5FBD9D9AF556540872F0F8DA63677E7023D27B304C

b59e9cd cargo.err  D3CF7DDC09DDFA2251B28C5AA0E3873FBA53DC8A9FCEE3CAA49F3110947899C9
b59e9cd cargo.json 53DB0FEDE59B43FD75DB0E29D8EE4F32E4093B94A00150B4D97277F88C41CC01
0ff8e0a inputs.json 0A8838995AB46FF3D7100BDC0D30C80362ABAA319331A81D3034108A8401E5F4
0ff8e0a cargo.json 19E7CE577D2613C0896C0FB53B1FD3B8636019827C7B4706369D69FA659BF950
0ff8e0a cargo.out  21AADC3B4464D58AE2DB4EEDF949A9B37729F7DD49046816FD0E266D67C612FF
0ff8e0a cargo.err  A38E06DA2229B65B25BCAC6C4CB52832EFA8DE4A2F7619C10003FC5F3808F556
0ff8e0a .exe       E7A44E5E25D17DD1FB3AF59713FECABA43731F26FBA1217509E5B51F22AEAFB7
ad835f6 inputs.json 5135FF3367772B7B7D381DA619C23791BFCB24DC4FC04B843945FDEF8CE19756
ad835f6 cargo.json 9361801B6DAB59BCD33FA15DF43EA190A9337ADBECF5D5521E1587B02E80518C
ad835f6 cargo.out  A7967594FF40E42EF993D1B343C01F506E0A60645683B94DD0A6C5214CE297BE
ad835f6 cargo.err  109849A0B853E5154BD25D67D2B649DE9C9973CEF13DC0D12DE0854BF3327AD3
ad835f6 .exe       77017181C20DC9A6E3A007C37F0F6122D337FE50C14D602B9D0DFC2949B1111A
both    .d         117595F5A87F5A26B50252DA578376CFC54E90FD687DBE2C2E10138B4D18C542
```
