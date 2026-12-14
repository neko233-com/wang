# Windows-first 集成验收

本页把 [PLAN 的功能完成](../PLAN.md) 与跨平台、发布证据分开。禁止把一个成功样例或总用例数当成整项完成；只把同一候选、同一构建配置的证明用于该候选。以下列的是当前阻挡 Windows 功能验收的代表性差距，不替代 PLAN 的全部条目。

| Windows 范围 | 已有可复现证据 | 尚不能签收 |
|---|---|---|
| 语言与类型 | VM 和默认 Cranelift PE；受检分支及循环、调用、字段等共用执行计划；具体标量泛型实例、完整有/无符号字面量、二进制浮点与受检 Result。 | 全表达式/异常清理的统一 IR；通用泛型与值/借用/逃逸模型；逐项完成基础矩阵，而不仅是保证符合现有源码。 |
| 并发与热换 | 受限任务续体、分支及计数循环真正休眠；本机线程、继承取消及错误回滚；C/.NET 宿主记录和插件实际更换。 | 普通 async 仍为同步语义，动态挂起、通用生命周期和热更在途状态尚未证明。 |
| BlackEngine | 独立的真实 Demo3D 模板和资源，在原 WGL 和 D3D12 真实硬件上运行；锁定 Demo2D 模板的动态精灵批次走原 WGL 与 D3D12，默认 Canvas 粒子走原 WGL；固定 Demo3D 测得新 WNGR1 跨进程恢复、逐位续玩和失败保留活态。 | 正式消费者仍未切换；World 或 D3D12 粒子、真实可见的 2D 工作流、BES1 快照兼容、窗口与安装、成功热换与失败回滚须分别给证。 |
| Hub 与 Editor | 直接原生生成 Windows GUI EXE，无需改 PE 头；[Hub 无窗口项目视图](validation/windows-x64-hub-views-4b341e1.md)与 [Editor 无窗口源码用例](validation/windows-x64-editor-headless-4b341e1.md)已实测。 | GUI 程序未在这组证据中启动；不能外推正式前台编辑、交接、安装或升级。 |
| Wang 分发 | [x64 MSI](validation/windows-x64-compiler-msi-4b341e1.md)真实建包、只读检查、解包后裸 PATH 下 VM 和原生编译可运行。 | Windows 实装/升级/回滚/卸载、签名及 Windows ARM64 实机仍独立。不能用 Wang CLI MSI 代替 BlackEngine 或 Editor MSI。 |

## 测试顺序

1. 并行实现时，每个改动只做针对性检查。各失败修复后，只重复受影响的检查。
2. 聚合进同一干净候选后，执行一轮 `pwsh -NoProfile -File scripts/verify-main.ps1 -Stable`。仅追加该批涉及、且标准门禁不包含的实际消费者验证。例如修改 Demo2D 精灵通路时才追加该真实 2D GPU 探针，不重跑已证明的独立 3D 路径。
3. Windows 的功能差距关闭后，才按 [PLAN](../PLAN.md) 启动 Windows 深度验收及 Kiri/其他实机。发布的全平台、长稳、安装和授权分别记账；日常 push 无需 GitHub Actions。
