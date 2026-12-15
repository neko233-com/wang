# WK1：挂起、取消、失败归属与分域清账的 Win64 私有回执

2026-12-15，Foshan Windows x64。仅记录源码 `3272a1f7c7a525b65bcec04145309753afce4440`，
树 `4a12dd958784e88bfa1a49bfea912a6ca74f98d1`，直接父
`f31bf6adcbe9bd26322a90688a92593613a40fcf`。
与[首例](generated-root-v2-receipt.md)不同，本例**先确认等待帧确实挂起，再取消目标**。
入口仍为 `cfg(test)` 生成的独立镜像，非对外 CLI 或默认运行时。

## 实测结果

`crates/wang-aot/tests/fixtures/windows_wk1_owned.wang.txt` 经检查、生成、自链接后，
只执行一次 `generated.exe`。PID 78160，无参数，独立空目录；BeforeExecution 挂起入组，
确认是本次 Job 成员且 Active=1 才恢复。15 s 外限内 1091 ms 退出 0，1096 ms 双 EOF，
1102 ms 完成回收。清理前后 Active 均为 0，未超时、未 Stop，目录仍空，镜像摘要不变。

stdout 215 字节（17 行，每行以 LF 结束），逐字节一致：

```text
service=1
parked=1
other_refused=1
applied=1
cancel_post=1
cancelled=1
panic=1
failed=1
receiver=2
turn=1
receiver_rn=1
scope_debt=0
peer_debt=1
pending_at_release=1
peer_natural=1
peer_final_debt=0
pending_final=0
```

stderr 38 字节，仅一行 `wang: task panic: wk1 parked observer` 接 LF。
**进程退出 0 表示私有判据成立，不表示等待者成功**。等待者自身终态是 Failed。

1. 检查器确定 `m0::main → m0::observe` 的 timer/launch 站点 12/20、
   操作数 `[15,23,24,0,1,3,4,5,8]`，独立计时器与 Cancel 站点 16/25、
   操作数 `[19,27,9,11]`。生成入口同步借用、撤销；不是从空 TLS 推出授权。
   开始前缺失授权和使用另一真实站点都须被拒，登记和调度状态保持初始值。
2. 30000 ms 只是尚未到期的目标；1000 ms 是同一服务代、另一所有者的计时器。
   在图锁内先验目标等待链和休眠索引、PC、身份及三个未清项，用同一真实授权向
   另一个计时器提出请求，确认拒绝、计数和双索引不变。该反例由测试观察层调用，
   不是额外 Wang 源指令。随后源中的取消仅一次生效，通知交接和终态分别核验。
3. 目标 Cancelled 对 Join 投递 false，真实生成的分支在接收者任务 TLS 内
   记录 Panic，等待者自身 Failed，未被改判成取消。接收者物理归还及通知收尾按
   `(incarnation, ordinal)=(2,1)` 对账；不再读取已移交的工作帧。
4. 本作用域清账时独立计时器仍存活且另负一项，随后它自行到期，服务退出、
   按原保留句柄确认信号并回收，最终账为零。内部 4 s 排空上限不是完成证据。
   上述判据来自 `windows_wk1_root_v2.inc`、`task_wk1_fs_root_v2.inc`
   的真实状态检查与输出，不是按经过时间推断。

## 执行链

每步独立预登记、有限 Job，根均退出 0，双流收完且已回收；表内为根退出耗时。

| 步骤 | PID | ms | 结果 |
| --- | ---: | ---: | --- |
| `cargo test --locked --offline -j2 -p wang-aot --lib --no-run --message-format=json-render-diagnostics` | 87888 | 28062 | debug 信息 0，独立目标，未复用旧 Wang 程序 |
| `wk1_owned_root_requires_the_correct_capabilities` | 116592 | 829 | 1 通过，92 过滤 |
| `emit_wk1_owned_v2` | 21292 | 60 | 精确 ignored，1 通过，92 过滤 |
| MSVC `cl /c` | 117400 | 785 | 根成功，另有本组成员，见下 |
| `ml64 /c` | 12524 | 40 | 同源栈桩 |
| `self_link_wk1_generated_v2` | 77136 | 71 | 精确 ignored，1 通过，92 过滤 |
| 私有 PE | 78160 | 1091 | 自然归零 |

三项 `linker::wk1_generated::` 测试使用 Cargo 唯一新生成的同一测试程序及同名
`.d`，来自 `debug/build/wang-aot/5582cceaffcbe411/out/`。仅自链接子进程收到
三份对象的 `WK1_{ENTRY,RUNTIME,STACK}_SHA256`。MSVC 工具目录 14.44.35207，
C 参数 `/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING=1 /DWANG_PRIVATE_WK1_GENERATED_ROOT_V2=1 /c wk1.c /Fowk1.obj`。
**C 编译 Job 不是自然归零**：根正常结束、双 EOF 后宽限 1800 ms 尚有一个本组
辅助成员，未确认身份，只对此 Job 执行 Stop，2659 ms 时 Active=0。核实对象稳定
后才汇编 `/nologo /c /Fochkstk.obj`；未重编。其余步骤未触发 Stop。

自链接 PE32+ AMD64 Console，62464 字节，7 节，入口 RVA `0x1630`，
仅 `kernel32.dll` 21 项导入。按源 COFF 重定位与镜像核对两次 After、一次
Launch、越域验证、Cancel、等待者 Panic 和失败检查。C 对象第 97 节通用等待
路径的 `SleepConditionVariableSRW` 未被镜像引用；它不是最终导入。
不能把对象全部未定义项当作链接后的调用证据。

## SHA-256

| 项 | 摘要 |
| --- | --- |
| Wang 样本 | `1273873B897153B542B1DB830F5043DD50AB7383CE998741B0CAEA5B7E185777` |
| Rust 测试程序 | `803B2B022535DBEDD29CAEAA9E66F77030029664B37D9529615AC246999E2251` |
| 同名 .d | `1BBC754C06129A199CAEB6AAB66EDF65ADC2A2BB6E0A018F490F35F1184D215F` |
| wk1.c | `35BA24B40545AC696C058F1A9B0D6EF8DC3041E6438F55633032BAD0CF97A355` |
| entry.obj | `E6015069F42DDF38AB3F62E78D8A4DBFD0B126B9F05CAD537D2923A0394F5FA4` |
| wk1.obj | `A8AA029B747C6B28635EC5D203C4E3C9E82E9F91E7E854D02C9757A0AC41C953` |
| chkstk.asm | `C58A91F3FE8C0FC901DB86482A827E9F3EBE6F3602FF179C6CCE11F7BD05BA60` |
| chkstk.obj | `88B82932A98960779FBEBA063B0EEFF5FC5F40D3CE039EABBE4F9AF8B2707CAF` |
| generated.exe | `3783C3FE0F282889DF238B1F04A60BA429496AA36C475603E38D0C6FA77954E3` |
| phase1.json | `A5242430091C8A28800A684DE518D48855B0AC2AD9D9AF4B54318218248B1A53` |
| cl.json | `D30BCD6583A7FBD86B3B4E07AB3FC34A5C9F33DB52B5E3F75AE05E1B2C0080BB` |
| phase2.json | `97A8874FC2799EDA3F9A74A35AFFB2A155DA29CC1C5FD1A2BCA3C587DB28C740` |
| link.json | `EBEDD63F394E3CA7A0BA315371E75F8D466DB6EC69339AAEDAE86A003781469B` |
| phase3.json（执行前） | `5B5756561ABADB6F6608F42A3F233908AC9D4F1EA4DBD85E1FFEDBF673DA3C96` |
| pe.json | `BA4E5729B7417707839A337FAD3C5F1A68C301AC42BE9B56C1A1704A05CC9505` |
| pe.out | `2BD64406771758747C6FF0A8F0F9426BB2642347012F7EC12CF8F581425D5866` |
| pe.err | `6E77A75944C8B5C5E0F573D15173A71511F2BDAA061A27512EBF96CA2C2F885B` |

## 边界

这不是普通源可自行选择的作用域或取消授权。没有证明非同步嵌套发起、任意
任务图、一般错误恢复、进程重用、Hosted 池、Case/V1、默认异步或跨平台。
接收者 R 证明句柄归还，不等于单独观察工作线程句柄已发信号；与服务线程
回收和外部进程 Job 归零分别记账。没有更新默认运行时对象。
