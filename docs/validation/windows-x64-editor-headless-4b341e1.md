# BlackEngine-Editor：Wang Windows x64 无窗口验证

2026-12-14，Windows x64 MSVC。实际 Editor 源码，不是替代样例；仅验证以下锁定组合：

| 输入 | Git 提交 |
| --- | --- |
| Wang CLI | `4b341e1bccac205846e00034a3321882f3e52a8a` |
| BlackEngine-Editor | `547710ac40ace8dffbda174cd571914212aed2d2` |
| wang-gui | `b8d882450c69df06b65b0e0ed8e1d82435cfb9ae` |
| BlackEngine（`damage-motion`、`player-emitter`、`spine43`） | `e327269880170ce1f89eb864b68b651c4beb895f` |

前后校验使用的是同一已构建 Wang CLI，SHA-256 `0A02E0ACF5272008FA7F2EB11159C98F6841D20F5F86ACFE370A09B41512747A`。使用 `git archive <提交> -- <路径>` 将必要受跟踪文件解包到新的同级目录 `BlackEngine-Editor/`、`wang-gui/`、`BlackEngine/`，保留原有相对路径依赖，不使用原工作树的未提交文件或生成物。未改动消费者源码和工程。

## 结果

| Editor 测试源 | 解释器 strict | Windows native strict |
| --- | ---: | ---: |
| `tests/scene.test.wang` | 28 | 28 |
| `tests/perspective_lenses.test.wang` | 3 | 3 |
| `tests/shot.test.wang` | 11 | 11 |
| 合计 | 42 | 42 |

原版 `tools/verify-headless.ps1` 默认入口退出 0：`ok=true`、`full=false`、`files=3`、0 跳过、0 失败、0 不支持。运行的是测试用可执行文件，不是 Editor 或玩家。

同一 Wang CLI 直接编译真实 `src/main.wang`：89 个模块、无插件；`wang.pack.json` 记为 `bin-aot` / `app`。独立 `PEReader` 确认 `BlackEngine-Editor.exe` 是原生 AMD64 `PE32+`，子系统为 `WindowsGui`（2）。没有后处理修改 PE，也没有启动该 EXE。尺寸 2,107,904 字节，SHA-256 `C97FC14DA0532FB4FBD84134C45BC51C557DCB212AC5D9C0589A5353365C48B7`。

## 复验

- 用上表提交作归档。Editor 取 `wang.toml`、`src`、`tools/verify-headless.ps1` 和表中三个测试；wang-gui 取 `wang.toml`、`src/gui.wang`、`src/windows.wang`；BlackEngine 取上述三包的 `wang.toml`、`packages/damage-motion/src`、`src/particles`、`src/core` 和 `src/lib/spine43.wang`。不归档用户工程、安装器、其他测试或现有输出。
- 在临时 Editor 根目录的独立 pwsh 7 进程中调用。`$Wang` 必须是上表提交的稳定 CLI 的绝对路径；`$Scratch` 为本次临时根目录。将 `WANG_HOME`、`LOCALAPPDATA`、`APPDATA`、`TEMP`、`TMP` 限定到该目录，清除已有 Wang 构建配置覆盖，且不传 `-Full`。

```powershell
pwsh -NoProfile -File ./tools/verify-headless.ps1 -Wang $Wang
& $Wang build-bin src/main.wang --backend native --no-plugins --mode app -o (Join-Path $Scratch 'production-native-pe')
```

两条命令均须退出 0；检查首条的 JSON 和逐文件日志、第二条的产物清单和独立 PE 头。不要启动产物。这不是可见窗口、GPU、玩家、完整 Editor 测试、BlackEngine MSI/安装、嵌入 ABI 或其他平台的验证；见 [消费者边界](../aot.md#consumers)。
