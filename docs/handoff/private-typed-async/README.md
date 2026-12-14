# 私有类型化异步原型交接

**这不是产品代码或公开 API。** 此目录保存上游工程未合入的 P01 源文件草案，供换机后复验。补丁不位于 Cargo 工作区，不会运行或参与正式编译。不要把它直接应用到主线：应先完成 [公开语义与同步旧示例迁移](../../ordinary-async-migration-proposal.md)，再实现正式类型化 await。

- 精确历史基线：`bc1e09e010e16a49c6a33e07b4baf511a419a6dd`。
- NEKO233 测试的隔离原型：`0c4e8bbe04bb5d47a98ddb2edb88213c1de9c923`（不是远端 main 的发布提交）。
- [源补丁](prototype.patch) 不含 `crates/wang-aot/assets/runtime-fs-x64-windows.obj`，不携带二进制。下一台 Windows 机器应从源重建。

复验只在单独、干净的历史工作树中执行。在官方仓库 PowerShell 中，先取得此交接目录的绝对路径：

```powershell
$patch = (Resolve-Path -LiteralPath 'docs/handoff/private-typed-async/prototype.patch').Path
git worktree add --detach ../wang-private-async-review bc1e09e010e16a49c6a33e07b4baf511a419a6dd
Set-Location ../wang-private-async-review
git apply --check -- $patch
git apply -- $patch
pwsh -NoProfile -File scripts/build-aot-runtime.ps1
cargo build --locked --offline -p wang-cli
cargo test --locked --offline -p wang-core --lib private_typed_completion_is_frozen_after_cleanup_and_drain
cargo test --locked --offline -p wang-cli --test resumable_task_parity private_typed_ordinary_async_vm_archive_and_default_pe
pwsh -NoProfile -File scripts/verify-windows-private-typed-async.ps1 -Wang target/debug/wang.exe
```

实际 NEKO233 证据：源码、重检归档、默认 PE 保持有符号 int32 极值与独立的 Pending／Ready／Cancelled／Failed；同样两个线程 ID 贯穿挂起，未新增等待线程。容量边界及提前释放观察者的受控对照新增 257 次完成单元分配和 257 次释放，不是 Task 注册表回收证明。原型只对私有实验标记开放，不替代正式语法、任务组、通用返回类型或宿主 ABI。不要在 main 打开实验开关。
