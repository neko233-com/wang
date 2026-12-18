# Wang 测试清单对比

用正式前端生成本机清单，再让 Wang 找出**原来可运行、现在不再可运行**的测试。即使总数不变，也会指出具体文件、函数和原因。不读测试源码、不启动测试、不据清单里的路径访问文件。

## Bounded Windows input

For local Win64 test discovery, use `wang run tools/test-plan/src/Windows.wang -- [--baseline PRIOR.json] [--allow-empty] CURRENT.json`. It uses the same CLI options and planner, but admits each inventory through the Windows held-file reader before JSON parsing: at most 1 MiB (1,048,576 bytes) per input, with one extra byte only to check EOF at the exact limit. Oversized input or malformed UTF-8 returns exit 2 and a diagnostic on stderr, with no report on stdout. The regular-file limit applies independently to current and baseline. The general package entry remains available for other hosts.

The checked VM uses `Bytes.IsValidUtf8` before the existing strict string conversion, so malformed text remains a normal diagnostic. This entry is qualified separately from the general package entry and from native AOT.

For a focused Windows check, pad a valid inventory with ASCII spaces to exactly 1,048,576 bytes and verify its report matches the unpadded input. Add one more space and require exit 2 / `LimitExceeded` with empty stdout. Run both with that file as current and as baseline. Independently check malformed UTF-8 in a quoted file label returns `InvalidUtf8`, never a changed label.

For performance evidence, measure the exact-limit two-file success as its own Windows VM run on the same machine and with byte-identical inputs. Record process creation to natural exit, both output hashes, and the no-leftover result. Compare with the previous CLI using the original source layout; do not report time from adjacent stage start timestamps as the new program runtime.

## 本地用法

在仓库根目录用 PowerShell 7。选择同一台主机、同一个测试根、相同的 profile、组和过滤串；先检查生产命令的退出码。以下两份样例故意用同名入口模拟修改前后，不会被普通目录扫描为测试文件。

```pwsh
$dir = Join-Path ([IO.Path]::GetTempPath()) ("wang-plan-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $dir | Out-Null
$prior = Join-Path $dir before.json
$now = Join-Path $dir after.json
wang test tools/test-plan/examples/before/Suite.wang --list --json > $prior
if ($LASTEXITCODE) { throw "before discovery failed" }
wang test tools/test-plan/examples/after/Suite.wang --list --json > $now
if ($LASTEXITCODE) { throw "after discovery failed" }
wang run tools/test-plan -- $now
wang run tools/test-plan -- --baseline $prior $now
$LASTEXITCODE  # 3: 有已发现的用例丢失
```

两边均为 1 文件、4 条可运行、1 条跳过、1 条排除。对比结果 `lost.by_file["Suite.wang"]` 中 `changed` 变为有参而被排除，`disabled` 变为 skip，`removed` 消失；`gained` 列出 `added`、`fixed` 和 `restored`。要复核真实修改，可在原选择范围内运行 `wang test tools/test-plan/examples/after/Suite.wang restored --strict -j 1`；这是另一次操作，函数过滤是子串而非精确匹配。未列出者先检查注解、签名、选区和改名，不能拿新增用例抵消损失。

## 接口与边界

- `wang run tools/test-plan -- [--baseline PRIOR.json] [--allow-empty] CURRENT.json`。也可导入 [Inventory.wang](src/Inventory.wang) 调用 `plan(current, baseline, compare, allow_empty)`，返回 `ok`（输入有效）、`allowed`（清单策略允许）、`error`、`value`。不用基线时传 `Json.Null(), false`。
- 退出 **0**：帮助，或策略允许。**3**：已产生报告，但发现损失、零行或没有可运行项。`--allow-empty` 仅放行当前 `tests`、`excluded` 均为空且无损失；不能放行全跳过、全排除或丢失。**2**：参数、读取、格式字段、计数或主机错误，不输出报告。JSON 语法错误沿用运行时诊断，非零且无有效报告。消费端同时检查退出码和格式。
- `wang-test-plan/1` 返回 `host`、`current` 计数、`allowed` 和 `status`（依次判定 `loss`、`empty`、`no-runnable`、`discovered`）。仅比较时给出 `baseline` 计数、`lost` 及 `gained`。两方向均为 `count` 与按文件、函数排序的 `by_file`；值是另一侧的 `missing`、`skip`、`ignore`、`platform:目标` 或 `excluded:原因`。动态键按字面量保存，文件名中的点和括号不是 JSON 路径。
- 身份是相对文件标签和函数名，区分大小写。`module` 是单次检查图内编号，不作跨次身份。单份清单中同键重复（含不同模块或跨 tests/excluded）直接拒绝。移动或改名按消失和新增处理；同名同文件的实现变化不在范围内。
- 仅接收正式 `wang-tests/1` 成功清单，主机字段限 `windows/linux/macos` 且双方一致，文件标签限规范相对形式。平台标签不匹配时必须标为平台跳过。`files` 可含过滤后没有行的入口，不虚构这些文件。输入须来自可信本地生产步骤；该版本没有完整选择参数和源摘要，工具不推测或认证它们。
- 只衡量发现清单，不代表已通过、可原生编译、已完成生命周期验证或任何私有运行时准入。工具在内存中读取选择集；建议按受影响组生成清单。本工具不自动选择要跳过的回归项。

## 核对同一次回归的已有结果

`wang run tools/test-plan -- --case-results CASES.json DISCOVERY.json` 使用同一次的正式 `wang test --list --json` 清单和已有 VM／Native 结果。上面的通用入口使用整文件读取，**没有 1 MiB 上限**，仅用于可信的小型本地 JSON。Windows 如需硬限制，改用持有文件入口 `wang run tools/test-plan/src/Windows.wang -- --case-results CASES.json DISCOVERY.json`；只有该入口对两个 JSON 文件各执行独立的 1 MiB 物理输入上限。该模式不能和 `--baseline` 或 `--allow-empty` 合用，不启动测试。

DISCOVERY.json 必须是成功的 `wang-tests/1` 清单。CASES.json 必须是 `wang-test-case-results/1` 对象，主机与发现清单完全一致，三个结果字段均为字符串数组；每个字符串是原始 `file::function` 标识。

把 `verify-main.ps1 -Stable` 记录的同次 `vm.txt`、`skipped.txt`、`native.txt` 中每个非空行原样放入对应数组（不要预先去重）。以下示例与一次真实回归无关：

```json
{
  "format": "wang-test-case-results/1",
  "host": "windows",
  "vm_passed": ["core.test.wang::roundtrip"],
  "vm_skipped": [],
  "native_passed": ["core.test.wang::roundtrip"]
}
```

工具只比较精确身份集合，忽略排序，不忽略大小写或文件名。每个 VM 身份必须只出现一次，Native 成功集也不得含重复身份。退出 0 表示 `wang-test-case-parity/1` 中三项 `vm_exact`、`native_exact`、`eligible` 均成立；3 表示集合不匹配，或发现清单有签名排除、没有可运行项；2 表示参数或读取被拒，或输入是有效 JSON 但清单／结果架构或主机不符。JSON 语法错误沿用 Json.Parse 的诊断和非零退出，不产生报告，不约定退出码为 2。不解析原始控制台日志，不认证结果或绑定提交，不能替代稳定回归脚本、运行结果计数、安装与平台门禁。

## 在另一个 Wang 工程中使用

将本工具的源码工程放入调用方能够访问的本地路径，然后在调用方 `wang.toml` 的 `[dependencies]` 中加入 `test_plan = { path = "相对路径" }`，在源码中 `import test_plan;`。调用 `test_plan.case_parity_report(discovery, receipt)`，返回包含 `ok`、`allowed`、`error`、`value` 的 JSON：合法输入的 `value` 是上面的版本化报告；无效输入的 `value` 为 null，错误由调用方处理。此 API 只接受内存中的 JSON，不执行 CLI 的 `main`，不读文件、不打印、不退出调用方，也不附带 Windows 文件读取器的输入大小限制。

仓库内可用 `wang run tools/test-plan/examples/package-consumer` 核对实际的 path 依赖调用。样例仅比较小型内存数据，既不是测试结果，也不要求运行测试工具或联网取包。常规安装提供 Wang CLI；本工具源码需独立放到调用方可访问的路径，不声明 MSI 或 CLI 内置工具。
