## MODIFIED Requirements

### Requirement: R7-wanglib-hot-swap — `.wanglib` 监听替换、整模块卸载/装载、失败回滚 [implemented]（2026-12-07 构建与测试实测）

`wang run -w <file>.wanglib` MUST 每 200ms 轮询归档内容，以实际交给解码器的字节为观测依据。mtime 单独变化不得重复入槽；不同字节即使同样长度与时间戳，也应重新校验。AOT `WANG_PLUGIN` 宿主也采用相同的内容观测，但仍使用原生插件的部署目标校验。两个入口都只把校验成功的新工程发布到 `reload_slot`，VM 在语句安全点换装、重启 `main` 并按 R5/R5b 迁移 hot 状态；失败分两层处理：

#### Scenario: R7-wanglib-hot-swap 场景
- **Given** watch 模式运行中的 `.wanglib`，**When** 被可装载新版覆盖，**Then** 出现 `[wanglib] unload old + install new`；**When** 覆盖为 schema 不兼容归档，**Then** 出现 `hot-swap rejected` 诊断，旧模块输出不受影响、进程不重启。

#### Scenario: CLI and native plugin watch distinguish archive contents from metadata
- **WHEN** either watcher observes an identical image after a touch or a temporary missing-file interval
- **THEN** it MUST NOT enqueue a replacement or restart the live entry
- **AND WHEN** a different image replaces it with the same length and modification time
- **THEN** the watcher MUST check that image and allow compatible code to take effect with hot state intact

**R7-wanglib-hot-swap 约束与验证依据**

- `open` 失败（损坏/ABI 不符/类型诊断）：watcher 打印 `[wanglib] reload rejected: <message>`，不发布新工程。
- 装载阶段迁移/初始化失败：`Vm::load` 内部回滚到旧工程，VM 在安全点丢弃坏工程，打印 `[wang] hot-swap rejected: <diagnostic>; old module kept serving`，**旧模块继续运行当前循环，不重启进程、不回卷旧 main**。

装载语义 MUST 为“卸载旧模块 + 安装新模块”：

- 旧工程的函数表、类型表、非 hot 全局 MUST 整体丢弃；旧模块独有函数 MUST NOT 在新工程中继续可调用。
- 新工程的函数、类型、全局 MUST 全部装入，新代码完全接管；方法改实现/新增/删除随整包 AST 替换生效（回归测试覆盖）。
- `hot var` 按 R5/R5b 迁移；不兼容时整体拒绝回滚，不留半更新 VM。

- 依据：`crates/wang-cli/src/main.rs`（`cmd_run_lib` watch 循环）、`interp.rs`（`reload_slot`/`publish_reload`/`take_pending_reload`、`load` 回滚、拒绝分支 eprint）、`crates/wang-host/src/lib.rs`（`wang_host_run_watch`）、`crates/wang-core/tests/hotswap.rs`、`tests/hotswap-smoke.ps1`
- 探测命令：`pwsh tests\hotswap-smoke.ps1`（构建 v1/v2/bad 三个 `.wanglib`，经 AOT 宿主进程换装：v1 累积 → v2 字段迁移 → bad 拒绝回滚）。
- 回归证据：单测 `hotswap_migrates_scalar_and_object_fields`（标量+对象字段保留、新字段 `@default`、旧字段丢弃、旧函数卸载/新函数安装）、`hotswap_rejects_field_type_conflict_and_keeps_v1_serving`（字段冲突拒绝后 v1 继续服务）、`hotswap_rejects_scalar_type_change`（标量冲突拒绝）；端到端冒烟实测 v2 行 `v2 c=4 hp=120 level=3 label=v2-room extra=7`，bad 包 stderr `` [wang] hot-swap rejected: `room.hp`: expected string, found int; old module kept serving ``，进程 PID 不变。
- 约束：半写入窗口由打包侧 `.tmp`+rename 规避；拒绝后 watcher 继续监控，下次可装载新版仍可换装。
