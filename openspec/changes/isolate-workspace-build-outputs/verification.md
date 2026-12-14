# Windows 本机验证：显式多成员构建输出隔离

NEKO233 Windows x64 MSVC，隔离树、离线构建。基线 `bc1e09e010e16a49c6a33e07b4baf511a419a6dd`，CLI SHA-256 `4B5D3EB146C69ECCEB0C56B8E6E4932EEDE4A2B545AE4843AE237258DE1F3818`，候选 CLI `314BDE51C26923C2E18306D41CAC4A0F812EC29B8EE3A98D98B586F7D4E722C4`。CLI 仅引用已有锁定 sha2 0.10.9，不改变运行时、依赖解析和成员发现。

## 同一普通两项目见证

工作区 `members = ["first", "second"]`，成员名同为 `overlap`，版本分别 0.1.0 / 0.2.0，入口分别输出 `first member` / `second member`。基线 `wang check --all` 两项目通过；`wang build --all --no-plugins -o shared` 也报告两项目成功，但两次写同一文件，只剩 0.2.0 清单和输出 `second member` 的 PE。

```powershell
wang build --all --no-plugins -o native-new
wang build --all --mode lib -o lib-new
```

候选对同一输入执行上述命令，均报告两个项目成功并打印各自目录。两个 PE 实际执行、两个源码归档通过 `wang run` 执行，各自的输出和清单版本吻合。候选 second PE 与基线唯一 PE SHA-256 完全相同。

| 成员 | 版本 | 原生 PE SHA-256 | 源码归档 SHA-256 |
|---|---|---|---|
| first | 0.1.0 | `B32EA7E762DDEE01F1C27CA49FE6BBA54F99855097D0FD53FCE1BF440D88EC17` | `F761CEAB514AE095840B575803EF36BCF145E8F11DEFEEDC4876492E8D951AC3` |
| second | 0.2.0 | `48E6BAAFFEC6ACDCC66FF9A3BBD759DFE381BF1E2CA92E3E917E4E0C0F9C58BF` | `762A855848A90A4B8EB4BF731FC0261899BE2D7B2A5D505B8EDEE52A66BF064F` |

## 自动用例和边界

- `cargo test --locked --offline -p wang-cli --test workspace_build_outputs`：3/3。实读 x64 PE 头、比较原生清单并运行根成员和两个同名嵌套成员；重复构建槽位不变。无 `-o`、单成员和无工作区输出不变。
- 普通预存文件占据较晚成员的输出槽位时，整个映射在任何钩子及首个成员的产物之前拒绝，文件内容不变。
- 严格 OpenSpec（`isolate-workspace-build-outputs` 与 `task-runner --type spec`）、新 Rust 两文件本机 rustfmt 与 Git 差异检查通过。

只验证受影响的 Windows 入口，未运行全仓或跨平台门禁。输出路径规划不改变调用方钩子；不提供并发修改输出目录时的文件系统事务。
