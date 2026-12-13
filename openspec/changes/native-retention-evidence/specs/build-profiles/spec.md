## MODIFIED Requirements

### Requirement: R4-manifest — `wang.pack.json` 元数据 [implemented]

除 `--emit-cpp` 外，`main.rs::write_pack_manifest` MUST 用 `serde_json` 写入 UTF-8 清单，含 `format = "wang-pack/1"`、`package`、`mode`、`target`、`source_files`、`entry_module`。清单只用于构建追溯，不得作为运行时授权或安全边界。

- `build-cpp`、wasm、`build-bin` MUST 在输出目录写 `wang.pack.json`。target 分别为 `native`、`wasm`、`bin`（VM）或 `bin-aot`（Cranelift）。
- `.wanglib` 构建 MUST 在归档旁写 `<stem>.pack.json`，target 为 `wanglib-<target>`。

#### Scenario: R4-manifest 场景
- **Given** 一次 server native 构建，**When** 读取 `wang.pack.json`，**Then** `"mode": "server"`、`"target": "native"`。
- **Given** 一次 `--target android` 的 lib 构建，**When** 读取 `<stem>.pack.json`，**Then** `"target": "wanglib-android"`。

#### Scenario: 原生保留证据
- **WHEN** Cranelift 成功构建或在同一目录随后改用 VM 成功构建
- **THEN** 仅前者 MUST 包含 `retention.format = "wang-retention/1"`，其他产物不得沿用旧报告。此增量已写待验。
