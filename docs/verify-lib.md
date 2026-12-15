# 普通 .wanglib 归档：从当前源码复现字节

`wang verify-lib` 回答一个问题：**如果用这份编译器和现在的本地源码，普通归档的字节还会完全相同吗？** 它不会修改旧包，不启动 Wang 程序，也不需要为项目先补 `stable_id`。可以在替换或回滚前保存一份报告。

## 用法

从仓库根目录执行（PowerShell 7）。下面只有第一步生成新文件；若已有归档，直接从第二步开始。

```pwsh
$dir = Join-Path ([IO.Path]::GetTempPath()) ("wang-repro-" + [guid]::NewGuid())
$lib = Join-Path $dir reader.wanglib
wang build-lib tools/test-plan -o $lib
if ($LASTEXITCODE) { throw 'package failed' }

wang verify-lib $lib --source tools/test-plan
$raw = wang verify-lib $lib --source tools/test-plan --json
$status = $LASTEXITCODE
$report = $raw | ConvertFrom-Json
if ($report.format -ne 'wang-verify-lib/1') { throw 'missing verification report' }
switch ($status) {
    0 { $report.evidence.candidate.sha256 }
    1 { $report.evidence.inputs; throw "different at byte $($report.evidence.first_difference)" }
    2 { throw $report.error }
    default { throw "verification failed: $status" }
}
```

- `--source` 必须明确指定可信的项目目录或 `.wang` 入口。请使用与打包时相同的入口；裸文件按正式工程发现规则继承最近的清单。
- `--target` 是**期望**的 `build-lib` 目标，默认 `server`，也接受 `android`、`ios`。只比较产物，不是设备验收。若产物来自 `wang build --mode lib --profile <名字>`，核对时传同一 `--profile`，仅限 server。
- 默认支持相对文件、内嵌库和本地 path 依赖。遇到非纯 path 的外部包即报 `E_VERIFY_NONLOCAL`，即使已经缓存也不尝试 Git。这表示**未核验**，不是判定旧包损坏。声明但未导入的包不加入结果。
- 可显式加 `--installed-lock`，对可信源码中的实际导入认证本机已安装的 Git 依赖。每条 Git 边必须由声明方的现有 `wang.lock` 锁到完整提交，根工程的传递约束不得冲突。只使用工作区干净、声明来源与 HEAD 一致的本地缓存，实际读取的清单、可选锁和普通 Wang 文件须与提交一致。缓存不完整或不一致时返回 2，不修复、不取包。显式模式不接受跨包文件导入、同根 path/Git 混用或从 Git 包委托到 path 包。
- 不运行 `before`、`after`、`on_fail`；若有代码生成，先准备好可信的生成结果再核对。不会联网取包、修复缓存、写锁、更新源码归档或生成配套清单。请使用本地、稳定的文件树；不会隔离远程文件系统挂载，也不会锁定所有输入并发写入。

## 读报告

命令行参数成功解析后，`--json` 输出一个 `wang-verify-lib/1` 文档。检查格式、`ok` 和进程退出码；参数语法错误由 CLI 自身处理，不保证产生报告。

| 退出码 | status | 含义 |
|---|---|---|
| 0 | `match` | `ok=true`，本次观察到的完整字节相等 |
| 1 | `different` | `ok=false`，已比较，首个差异从 0 计；一份是另一份前缀时指向短者末尾 |
| 2 | `unverified` | `ok=false`，参考源码、锁、选项、依赖或文件有问题；`error` 说明原因，`evidence=null` |

前两种结果的 `evidence` 包含 `expected` 和 `candidate` 的字节数及小写 SHA-256、`first_difference`（相同为 null）、**本次参考源码**的包名、版本、编译器版本、目标、ABI、入口，以及按归档相对名排序的 `inputs[].name/sha256`。这些名字不是可打开的路径或永久身份。两个时点的参考清单可定位哪份源码改变；清单相同但字节不同时，继续检查编译器版本、目标、包元数据和有效模块策略。

候选只按普通文件读取，不解析其内容。字节不同不表明它无法加载，字节相等也不代表签名、发布许可、热迁移、配套 `.pack.json` 或启动检查通过。只比较普通编码实际包含的内容，不对所有配置、钩子或锁文件的原文作身份承诺。带 `--provenance` 的归档应改用[来源核验](archive-provenance.md)，不能把这一命令当作身份认证。

## Additive failure fields

仅在 `--json` 返回退出码 2 时，`wang-verify-lib/1` 追加 `failure_stage` 和 `diagnostics`。`error` 仍是原有文本，单独读取它的工具不需要改动；退出码 0/1 的文档及默认文本输出不变。新调用端应容许将来新增字段。

| `failure_stage` | 边界 |
|---|---|
| `options` | 目标或目标与 profile 的组合无效 |
| `reference_setup` | 工程发现、入口或 profile 无法使用 |
| `reference_validation` | 本地依赖、锁、源码或模块权限检查未通过 |
| `reference_encoding` | 受检参考工程不能编码为所选目标 |
| `candidate_read` | 候选无法作为稳定的普通文件读完 |

`diagnostics` 按[查询诊断](query-diagnostics.md)的既有次序和字段返回参考工程诊断，包括现有代码、文件、行列和 UTF-8 起止字节 `span`（结束位置不含在内）。没有诊断的位置或代码仍为 `null`；没有检查器诊断时数组为空。候选从不解码，所以不会为候选字节猜测源码位置。
