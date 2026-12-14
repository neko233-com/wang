# 编译链端到端门禁（chain gate）

> 以下是旧提交的历史证据，不是当前命令清单。现有第 5 步使用 `wang build` 直接生成 Cranelift 可执行文件，见 [当前入口](aot.md)。

> 历史记录：下表仅反映旧版脚本的运行结果，源码导出已删除。当前 [chain_gate.ps1](../scripts/chain_gate.ps1) 与旧记录的步骤和计数不能直接比较。
> 实测日期：2026-12-11。编译器：`target\debug\wang.exe`，`wang 1.0.0`。入口：`examples\hello.wang`。

## 怎么跑

```powershell
pwsh -NoProfile -File .\scripts\chain_gate.ps1
# 可选：-Entry <路径>  -WangBin <wang.exe>  -TimeoutSec 120  -ListOnly
```

- 只写 `%TEMP%\opencode\chain-gate`，每次运行先清空重建（幂等）；仓库只读，入口只读。
- 状态：`PASS` 实际执行且通过；`FAIL` 执行但断言失败；`SKIP` 仅工具链真缺，打印确切错误文本。
- 退出码：`0` = 无 FAIL（允许 SKIP），`1` = 有 FAIL。stdout 比对是**原始字节**（SHA256 + 逐字节），不是文本近似。

实跑结果：**11 PASS / 0 FAIL / 0 SKIP，exit 0**（连续跑三次一致）。

## 旧版逐步命令、真实输出、结论（不要按此表运行）

| # | 命令 | 真实输出摘要（实测） | 状态 |
|---|---|---|---|
| 1 | `wang format --check examples\hello.wang` | `1 file(s) checked, 0 formatted`（exit 0，35–42 ms） | PASS |
| 2a | `wang check examples\hello.wang` | `ok: 1 module(s), 1 function(s), 0 struct(s)` | PASS |
| 2b | `wang check --ownership examples\hello.wang` | 上行 + `ownership: ok (single-owner model)` | PASS |
| 2c | `wang check <temp>\profile-fixture --profile gate` | 临时 fixture 带 `wang.toml` `[modules.profiles.gate]`（deny `gpu`）；`ok: 1 module(s), 1 function(s), 0 struct(s)` | PASS |
| 3 | `wang run examples\hello.wang` | stdout `hello wang, total = 10\n`（23 字节，SHA256 `151e155c7093d7089081164eb403a4ee34bf7257855c9b6ebe6a389564584ac3`），exit 0 | PASS |
| 4 | `wang build-bin --backend native --no-plugins examples\hello.wang -o <temp>\bin` | `wang-aot: wrote ...\bin\hello.exe (1 module(s), plugins off)`；产物 stdout 与步骤 3 逐字节一致 | PASS |
| 5 | `wang build-cpp examples\hello.wang -o <temp>\cpp` | `wang2cpp: generated ...\hello.cpp` + `wang2cpp: built ...\hello.exe`；产物 stdout 与步骤 3 逐字节一致 | PASS |
| 6 | `wang build examples\hello.wang --target wasm -o <temp>\wasm` | `wang wasm: wrote ... (bundle: 1 module(s), runtime: 1269 KB)` + serve 提示；三件套齐全；`bundle.json`：`format=wang-bundle/1`、`entry=hello.wang`、`files=1`（每项含 `name`/`source`）；`wang_wasm.wasm` 首 4 字节 `0061736d`；`node tests\wasm_smoke.mjs <dir>` 输出同步骤 3，stderr `wang wasm ok (abi 1)`，exit 0 | PASS |
| 7a | `wang build-lib examples\hello.wang -o <temp>\entry.wanglib` + `wang run <lib>` | `wanglib: wrote ... (1 module(s), 0 KB)`；8 字节前缀 `WANGLIB\x01`，后续 JSON header 解析成功；消费 stdout 与步骤 3 一致，stderr `[wanglib] installed hello v1.0.0 (1 module(s), entry hello.wang)` | PASS |
| 7b | 临时 v1/v2 `.wanglib` + `wang run <lib> --watch`，运行中替换归档 | v1 输出 `hot tag=v1 n=5` → 换入后 `hot tag=v2 n=7`（`hot var counter` 延续，非重启）；stderr `[wanglib] watching ...; replace it to hot-swap`、`[wanglib] unload old + install new: hot_v2 v1.0.0 (1 module(s)) in 2–9 ms`（三次实测） | PASS |
| 8 | 再次 `wang run examples\hello.wang` | stdout 23 字节，SHA256 与步骤 3 相同 | PASS |

步骤 3/4/5/6/7a/8 六条路径输出同一 SHA256 `151e155c…454ac3`——解释器、Cranelift AOT、wang2cpp C++、wasm Node smoke、`.wanglib` 消费、二次 run 的 stdout 完全字节一致。

## 旧版可用 / 不可用矩阵（不表示当前支持）

| 能力 | 状态 | 证据 |
|---|---|---|
| `format --check` / `check` / `check --ownership` / `check --profile` | 可用 | 步骤 1、2a/2b/2c 实跑 exit 0 |
| `run` | 可用 | 步骤 3、8，含 `-w` 之外的普通路径 |
| `build-bin --backend native --no-plugins`（Cranelift AOT） | 可用 | 步骤 4，`hello.exe` 运行输出一致 |
| `build-cpp`（wang2cpp） | 可用 | 步骤 5；无需外部 C++ 编译器 |
| 外部 C++ 编译器（PATH 上 `cl`/`g++`/`clang++`/`cc`） | 缺失但**不阻塞** | `Get-Command` 四项均 `CommandNotFoundException`；`wang targets` 显示 `windows / x86_64-pc-windows-msvc / ready (host / in-tree PE linker)`，build-cpp 用 in-tree PE linker 成功 |
| `build --target wasm` 三件套 + bundle 校验 | 可用 | 步骤 6 |
| Node 侧 wasm smoke | 可用 | `node v24.19.0`，`tests\wasm_smoke.mjs` exit 0 |
| `build-lib` + 一次性消费 + `--watch` 进程内热换装 | 可用 | 步骤 7a/7b |
| `npm` | 阻塞（本链不需要） | 执行策略拦 `npm.ps1`：`无法加载文件 ... npm.ps1，因为在此系统上禁止运行脚本` |
| WiX / MSI 打包 | `[blocked]` | WiX **并非缺失**：`C:\Program Files\WiX Toolset v7.0\bin\wix.exe` 存在，`--version` = `7.0.1+642f1a0`；但 `scripts\build-msi.ps1 -Version 1.0.0` 失败，原文：`wix.exe : error WIX0118: Additional argument '-arch' was unexpected. Remove the argument and add the '-?' switch for more information.` → `wix build failed (exit 1)`。脚本只读参考，未改。 |
| 交叉目标（linux/android/macos/ios/arm64） | `[blocked]` | `wang targets` 均 `missing compiler (cross C compiler)`；未验证交叉产物 |

## 缺口：仍未验证 / [blocked]

- **MSI 打包**：`[blocked]` WiX 7.0.1 拒绝 `-arch`（WIX0118）。`build-msi.ps1` 需要改 CLI 参数才能出包；本车道只读参考，不动该文件。`dist\` 里已有的 `.msi` 是历史产物，本轮未新生成。
- **浏览器内加载 wasm**：未验证。本链只跑 Node harness；`index.html` 仅校验存在，未在浏览器打开验证。
- **`wang test` 双端全绿**：未验证。本车道未新建 `tests\chain_gate.test.wang`（门禁本身是 PowerShell 脚本），且按要求未跑全量测试套件。
- **模块裁剪**：`build-bin --profile` / `--prune`、`build --profile` 的裁剪产物未验证；本链只在 `check --profile` 上验证了 profile 解析路径。
- **AOT 插件宿主**：`build-bin` 固定 `--no-plugins`；含 `wang_host.dll` 的插件引导路径（`WANG_PLUGIN`）未在本链验证；仓库已有 `tests\hotswap-smoke.ps1` 等脚本可读，但它们会写 `build\`，故本链用临时 fixture 替代，只覆盖解释器 `.wanglib --watch` 换装。
- **`analysis`（heap/live/pprof）**：未验证。
- **任意非 hello 入口**：`-Entry` 参数可用，但未用其它入口实跑；非终止型入口在步骤 7a 一次性消费会超时，脚本按“前缀一致”放行并标注。
- **失败分支（SKIP / FAIL 输出路径）**：逻辑已写但未通过人为移除工具链实测；本轮所有步骤均 PASS。

## 旧版产物位置

`%TEMP%\opencode\chain-gate\`：`step03.run.stdout`/`.stderr`、`profile-fixture\`、`bin\hello.exe`、`cpp\hello.cpp` + `hello.exe`、`wasm\`（`index.html`/`wang_wasm.wasm`/`bundle.json`/`wang.pack.json`）、`entry.wanglib`、`hot\`（v1/v2/live `.wanglib` 与 watch 日志）。每次运行先清空，可被安全删除。
