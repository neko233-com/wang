# Windows-first 集成验收

本页把 [PLAN 的功能完成](../PLAN.md) 与跨平台、发布证据分开。禁止把一个成功样例或总用例数当成整项完成；只把同一候选、同一构建配置的证明用于该候选。以下列的是当前阻挡 Windows 功能验收的代表性差距，不替代 PLAN 的全部条目。

| Windows 范围 | 已有可复现证据 | 尚不能签收 |
|---|---|---|
| 语言与类型 | VM 和默认 Cranelift PE；受检分支及循环、调用、字段等共用执行计划；具体标量泛型实例、完整有/无符号字面量、二进制浮点与受检 Result。 | 全表达式/异常清理的统一 IR；通用泛型与值/借用/逃逸模型；逐项完成基础矩阵，而不仅是保证符合现有源码。 |
| 并发与热换 | 受限任务续体、分支及计数循环真正休眠；本机线程、继承取消及错误回滚；C/.NET 宿主记录和插件实际更换。 | 普通 async 仍为同步语义，动态挂起、通用生命周期和热更在途状态尚未证明。 |
| Wang 分发 | [x64 MSI](validation/windows-x64-compiler-msi-4b341e1.md)真实建包、只读检查、解包后裸 PATH 下 VM 和原生编译可运行。 | Windows 实装/升级/回滚/卸载、签名及 Windows ARM64 实机仍独立。不能用 Wang CLI MSI 代替 BlackEngine 或 Editor MSI。 |

## 历史产品证据（不阻挡语言签收）

以下只记录原候选。先完成 Wang 的生产稳定验收，再安排 BlackEngine 和 Windows Editor；不维护 BlackEngine-Hub，不把历史 Hub 验证转为待办。

| 产品 | 已验证范围 | 证据限制 |
|---|---|---|
| BlackEngine | 独立的真实 Demo3D 模板和资源，在原 WGL 和 D3D12 真实硬件上运行；锁定 Demo2D 模板的动态精灵批次与默认 Canvas 粒子均走原 WGL 与 D3D12；固定 Demo3D 测得新 WNGR1 跨进程恢复、逐位续玩和失败保留活态。 | 正式消费者仍未切换；World 粒子、真实可见的 2D 工作流、BES1 快照兼容、窗口与安装、成功热换与失败回滚须分别给证。 |
| Hub 与 Editor | 直接原生生成 Windows GUI EXE，无需改 PE 头；[Hub 无窗口项目视图](validation/windows-x64-hub-views-4b341e1.md)与 [Editor 无窗口源码用例](validation/windows-x64-editor-headless-4b341e1.md)已实测。 | GUI 程序未在这组证据中启动；不能外推正式前台编辑、交接、安装或升级。 |

## 测试顺序

1. 开发期只做相关的局部检查。同一阶段合并验证，失败只复验受影响的组；不以一次主线推送触发整仓或跨平台门禁。
2. Windows 功能与必要重构全部完成后，在同一干净候选执行 `pwsh -NoProfile -File scripts/verify-main.ps1 -Stable`，按[本机 CI](local-ci.md)补齐 Deep、未涵盖的必要消费者与[正式质量门禁](../PLAN.md)。
3. Windows 签收后再用 Kiri 验 Linux/Windows x86_64（容器验证按真机记账）、Mac 验 Darwin，随后验 iOS、Android ARM64。平台、长稳、安装和发布授权分别记账。日常验证不启动 GitHub Actions。
