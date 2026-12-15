# WK1：Hosted x64 编译边界与双对象核对（私有，尚未执行）

本组只有两个独立的 C 翻译单元。**不链接，不执行，不替换运行时，不将对象交给
Wang。** [FS 边界](fs-compile.md) 需要无 CRT 的单独对象；本页核对 Hosted 的
真实 Windows SDK、CRT、池与生命周期源码，以及尚未接入的声明边界。
两者都不是任务能运行、跨后端一致、关闭空读能传播错误或 ABI 已打通的证据。

## 来源与一次性投影

`8ea0973` 的 FS 源及夹具不变。只拣入 `5b77f40`、`4c650dd` 与 `5ed2289`
的三个纯新增片段，得到合成源 `338bfeeea460cdfe7349243a8ceabdc7ac52aa43`
（树 `d5db881692d4cba6c4a1bf6ee23b45cc6083d0ca`）。公用调用核仍为
`891139f`，Channel owner 为 `5510712`。不能把后续同名分派实现当作此版本。

`tests/fixtures/New-Wk1HostedLayout.ps1` 仅用于这次编译。读取**原始字节**并验证
两个 SHA256 后，顺序提取如下片段（从 1 起，含首尾，UTF-8 无 BOM、CRLF）。
不签入第二套手写声明，不包含任何 FS TLS、系统 API、旧终态实现或旧池。

| 输入 | SHA256 | 取用 |
|---|---|---|
| runtime.c | `8B9DC801BD1E1890BAE0F0E344969BF1522F3DA773316D308E410DCF99FAA50A` | 23–122 共用解码器；129–139 实际别名；1900–1988 回调与记录；1996、1998–2001 四个图存储和上限 |
| task_terminal_fs.inc | `00ABC8E6774C1C65846A2EA3F20E1E319B41DE634B9C2DCAB4CA5AF42F9D898C` | 22、90 两个函数头的末尾 ` {` 改为 `;`，只取声明 |

输出只允许是独占仓外空目录下首次创建的 `wk1_hosted_projection.inc`，207 行、
8746 字节、SHA256 `E49AC17CE1583647B217AE555FE937419FBF6FDF92905F154DDDA8764F484B3E`。
原文、换行、区段或输出改变一律停止，不能临时改预期。Hosted 夹具还需通过
Win64 指针宽度、结构大小与偏移检查，特别是 `LONG` 标志 4 字节、`tok` 地址字
8 字节；后者不是实际标志大小。原 FS 的 i64 解引用不能拿来实现 Hosted 终态。

## 单组检查单（待批准，非回执）

- [ ] 核准同一私有提交、全输入 Git blob 与实盘原始字节。清空继承的编译/链接
  选项、强制头、旧角色与 Wang 覆盖项。选择 VS 2022 Community 的
  MSVC 14.44.35207 Hostx64/x64（cl 19.44.35228.0，dumpbin 14.44.35228.0）及
  Windows Kits 10.0.26100.0。独占进程环境下限定 VC include 及 SDK 的
  ucrt、shared、um、winrt、cppwinrt；核对 `/showIncludes` 每个实际命中和哈希。
- [ ] 同一次预登记 `BeforeExecution` 限时 Job，两个独立 `/c`，分别捕获输出。
  FS 使用其原参数 `/Zl /GS-`；Hosted 使用 `/MT` 静态 CRT 与正常安全检查，
  不共用宏、预编译头或目标路径。以下只列 Hosted 输入，工作目录为仓库根；
  所有路径必须是本次获批的全新私有路径，不执行正式构建脚本。

```powershell
$fixture = 'crates/wang-aot/tests/fixtures'
& "$fixture/New-Wk1HostedLayout.ps1" -OutputDirectory $emptyStage
& $cl /nologo /O2 /TC /MT /Brepro /showIncludes /c /DWANG_WK1_HOSTED_COMPILE_ONLY=1 "/I$emptyStage" "/Fo$hostedObj" "$fixture/windows_wk1_hosted_compile.c"
if ($LASTEXITCODE -ne 0) { throw 'Hosted boundary compile failed' }
& $dumpbin /nologo /headers /symbols /relocations /directives $hostedObj
if ($LASTEXITCODE -ne 0) { throw 'Hosted object inspection failed' }
```

- [ ] 保存命令、原始 stdout/stderr、返回值、工具/源码/对象 SHA、作业归属和
  清理后活动进程零的证据。任何编译错误都不是预期通过；任何新诊断需记录并复核。
  不自动重跑，不能用链接器、CLI、已有产物或运行结果替代对象核对。
- [ ] 检查两个全新 AMD64 COFF 各自的节、符号、指令、实际重定位，**独立**
  区分 UNDEF、已定义符号与仅出现在文本中的名字。FS 保持原清单的五个
  `wk1_compile_requires_*` 缺口和 `wk1_fs_missing_program`，不得混入 Hosted 依赖。
- [ ] Hosted 独有 `wk1_hosted_requires_fs_resume_unindex` 和
  `wk1_hosted_requires_fs_task_finish` 均必须是 UNDEF 且有代码重定位；不允许
  FS 缺口、FS worker/TLS 接口、应用入口或任何真实旧终态函数体。不得补定义。
  数据根 `wk1_hosted_` 加 start/register/block/shutdown、collect/finish 和
  publish/exchange/close/withdraw/reap 共 11 个，须分别指向真实函数。
- [ ] Hosted 核对 CRT 指令、TLS 存储和 `_beginthreadex`、calloc/free、
  GetCurrentThreadId、GetTickCount64、InitOnceExecuteOnce、SRW、条件变量、
  WaitForSingleObject 与 CloseHandle 等依赖，区分 SDK 的 `__imp_` 前缀、内联、
  安全检查与编译器助手。预先列出的缺口是**必见**项，不是放行所有额外引用；
  逐项解释其他 UNDEF。COFF 依赖不等于最终 PE 导入。

## 仍未解决

- [ ] 在真实产品源码中一次抽出共享声明、解码与唯一图存储，去掉这次投影。
  由同一图所有者提供 unindex 和唯一终态级联，通过对应执行器在 G 内读本机
  标志；不得把 FS 的 token 指针、旧池 TLS 或句柄强转成当前资产。
- [ ] 认证真实入口及已登记的第一个目标、生成 thunk 和所有权，统一所有交接
  与阻塞前扩容；实证线程注册/复用、真实关闭、取消、故障保管、余批和退池。
  静态类型、COFF 或空 TLS 都不能授予执行权。FS V2 的公用派发及隔离恢复、
  Hosted 失效路径、Channel 的语言错误映射和运行期兼容验收仍分别欠账。
