## MODIFIED Requirements

### Requirement: R4-manifest — `wang.pack.json` 元数据 [implemented]

每次非 `--emit-cpp` 的 `build-cpp` / wasm 构建 MUST 在输出目录写 `wang.pack.json`；`build-bin` MUST 在输出目录写同名清单且 VM 为 `target = "bin"`、Cranelift 为 `target = "bin-aot"`；每次 `.wanglib` 构建 MUST 在归档旁写 `<stem>.pack.json`。文件 MUST 是 UTF-8 JSON，含 `format`、`package`、`mode`、`target`、`source_files`、`entry_module`。

- 依据：`main.rs::write_pack_manifest`；`serde_json` 序列化
- 约束：`format` 固定为 `wang-pack/1`；`target` 对 build-cpp 为 `native`，wasm 为 `wasm`，build-bin 按后端为 `bin` 或 `bin-aot`，lib 为 `wanglib-<target>`。
- 约束：元数据只用于构建追溯，不得被运行时读取为授权或安全边界。

#### Scenario: R4-manifest 场景
- **Given** 一次 server native 构建，**When** 读取 `wang.pack.json`，**Then** `"mode": "server"`、`"target": "native"`。
- **Given** 一次 `--target android` 的 lib 构建，**When** 读取 `<stem>.pack.json`，**Then** `"target": "wanglib-android"`。

#### Scenario: 原生保留证据
- **WHEN** Cranelift 成功构建或在同一目录随后改用 VM 成功构建
- **THEN** 仅前者 MUST 包含 `retention.format = "wang-retention/1"`，其他产物不得沿用旧报告。此增量已写待验。
