# Wang 语义对照与证据

解释器是语义基准，Cranelift 是唯一原生后端。承诺支持的能力须在相应后端保留值、求值顺序、副作用和失败行为。未实现的路径须显式拒绝，不得静默回退、改用指针身份或伪造默认值。设计目标、已实现范围和实机证据分别看[基础契约](foundation.md)、[语言参考](language-reference.md)与[计划](../PLAN.md)。

## 执行面和当前验收

| 面 | 入口 | 如何记账 |
|---|---|---|
| VM | `wang run <源文件>` | 记录源级结果、诊断和可观察行为，作为对照。 |
| Cranelift | 默认 `wang build` 或 `wang build-bin --backend native` | 检查产物的 `bin-aot` 标记，并直接执行本次生成的 PE；显式 hosted 和默认自链接分别记账。 |
| 实验 Wasm | 见 [Wasm 边界](wasm.md) | 不是当前 Windows 功能门禁。浏览器、Node、宿主能力和独立平台各需要实测。 |

显式 VM 自包含包、`.wanglib`、C/.NET 嵌入宿主与插件是消费或打包路径，不增加原生后端数量。是否可热换、可在目标平台装载或满足外部 ABI，必须独立验证。命令与产物见[编译链](compilation-chain.md)及 [AOT 迁移](aot.md)。

开发只跑受影响的路径，例如针对同一个文件执行两次不同后端的测试；入主线前同一干净 SHA 跑一轮 [Windows 稳定门禁](local-ci.md)。不要用成功运行的少量探针替代完整候选证据。

```powershell
wang test ./tests/checked-wide-integer-literals.test.wang --strict
wang test ./tests/checked-wide-integer-literals.test.wang --native --strict
```

对照记录须写明提交、目标、配置、输入、出口与证据路径。确定性案例比对输出原始字节及必要的状态；并发案例核对每个任务的事件顺序、全部事件和终态，不要求独立任务线性排列相同；时间戳或随机值只在规范定义允许时按归一化方式比较。对负例，区分预期诊断、未支持、未运行和不一致，不能把几种状态合计成「通过」。

## 已有证据与保留边界

这些是已记录的代表性子集，不是已完成的全语言矩阵。请使用对应收据里的准确提交和测试条件。

| 范围 | 可核验的证据 | 不由此推断 |
|---|---|---|
| Win64 VM 与原生全套 | [ff1e5d4](validation/local-ci-ff1e5d4.md)：各 56,311 项，4 个预期 VM 跳过，0 失败、0 原生不支持；[4dadb29](validation/local-ci-4dadb29.md)另有其独立收据。 | 不能沿用到新的 SHA 或其他平台；通过数不是全功能签收。 |
| 类型化语句、数值、容器 | [可执行语句流](executable-statement-flow.md)、[宽整数字面量](../openspec/changes/check-wide-wang-integer-literals/verification.md)、[具体嵌套序列等值](../openspec/changes/execute-nested-sequence-equality/verification.md)分别钉住分支/循环、精确整数位和已知元素类型的结构比较。 | 不推断完整统一表达式/异常清理，也不推断擦除容器、只读背板或任意对象的等值行为。 |
| 类型、布局与调用 | [受限标量特化](specialized-scalar-generics.md)、[类型/所有权](ownership-model.md)、[运行时 C ABI](embedding.md)描述已验证的受检签名与边界。 | 不推断通用泛型、所有借用或值结构都能跨 FFI，也不把内部载体当外部 ABI。 |
| 任务、文件与子进程 | [可恢复任务](resumable-task-join.md)、[文件与进程](fs.md)、[子进程收据](../openspec/changes/verify-win64-child-console/verification.md)；Win64 测到子进程无可见控制台且正确捕获两路输出。 | 后台控制台关联不等于有可见窗口；不证明桌面闪窗、通用异步、真实窗口生命周期或其他宿主。 |
| 库、JSON 和宿主服务 | 逐库看[内置/官方库边界](libraries.md)、[JSON](json.md)、[I/O](io.md)、[FFI](ffi.md)及 [Win64 AOT](aot-cranelift.md)。 | 同名方法、引入包成功或纯计算输出不能证明系统服务、TLS、每种授权模式或独立库的真实消费。 |

## 历史快照

2026-12-10 的临时探针审计记录 VM 251 通过、1 跳过；当时的原生运行记录 243 通过、1 不支持；Node 中 hello/tour 冒烟成功。它们是当日范围和工具链的观测。已退役源码导出器的旧列、错误文本和修复清单仅留在 Git 历史，不作为重跑指令、当前缺陷或必签矩阵。这份文档新增或变更，不会自动为未覆盖的能力签收。
