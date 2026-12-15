## MODIFIED Requirements

### Requirement: R2-cap — 能力令牌 [implemented]

默认授予 `read` + `write` + `traverse`；`delete` 默认撤销。令牌分四类：`read`、`write`、`delete`、`traverse`；`all` 一次授予全部。

- `read` 守卫读文本 / 读字节 / reader 打开 / `stat` / `exists` / 复制来源。
- `write` 守卫写文本 / 写字节 / 追加 / 原子写 / writer 打开 / 建目录 / 复制目标 / 重命名 / 建 symlink。
- `delete` 守卫 `remove` / `remove_all`。
- 授权删除也 MUST 在遍历前拒绝删除沙箱根。
- `traverse` 守卫 `walk`。
- 未授权操作 MUST 返回 `PermissionDenied`，且不改动文件。
- `fs.grant(cap)` / `fs.revoke(cap)` 接受上述令牌名；未知令牌名返回 `InvalidPath`。

#### Scenario: R2-cap 场景

- **WHEN** 已授权删除，调用 remove 或 remove_all 删除 . 或 child/..
- **THEN** 返回 SandboxViolation，根内文件不变。

- **Given** 默认能力，**When** 删除文件，**Then** `kind == "PermissionDenied"`，文件仍存在。
- **Given** `fs.grant("delete")`，**When** 删除，**Then** 成功。

#### Scenario: 复制按来源和目标分别授权

- **WHEN** VM 或 Windows x64 自链接程序请求 `Sys.FsCopy(from, to)`
- **THEN** 在解析两条路径前 MUST 先检查来源的 `read`，再检查目标的 `write`。任一缺失即拒绝，不访问文件；对不含 NUL 的普通路径，`PermissionDenied` 信封的 `path` 是首个未授权参数的原路径。两项都缺失时来源优先。
- **AND** 只有两项都授予时才继续现有路径检查。两个独立的普通文件间复制成功后目标字节与来源一致，来源不变；重命名不适用这条双授权规则。
