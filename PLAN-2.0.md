# Wang 2.0 与 BlackEngine 规划（未来规划，非执行计划）

> 生效：2026-12-09。本文件是**未来能力规划**，不替代 `PLAN.md`（1.0 执行计划）。冲突时 1.0 交付优先，本文件只规定 1.x → 2.0 的方向、硬指标与顺序。
> 规格落点：`agent-rule/specs/<capability>/spec.md`，新增能力先写 `[planned]` 规格再动手。
> 全流程用 OpenAgentRule（`oar`）驱动，取代 OpenSpec。全局规则在 `~/.agent-rule`，项目规则在 `agent-rule/`。

---

## 0. 为什么是这两个东西

Wang 不是通用脚本语言，是**自研游戏引擎的内核语言**。所有语言决策按“能否支撑 BlackEngine 上线”倒推：

- 引擎要**无 GC**、可预测帧时间；
- 引擎要**热更**（手游合规、线上修 bug）；
- 引擎要**跨端**（PC / iOS / Android）；
- 引擎要**贴系统**（Windows 桌面宠物、托盘、透明窗口、DWM 合成）；
- 引擎要**裁得干净**（包体即成本，小游戏/小工具不能背全量标准库）。

一条不满足，引擎就是玩具。

---

## 1. 开发流程：OpenAgentRule 接管

状态：`[implemented]`（2026-12-09 迁移完成）。

| 项 | 位置 |
| --- | --- |
| 全局规则 | `C:\Users\14170\.agent-rule`（`oar init --global`） |
| 项目规则 | `agent-rule/project.json`、`agent-rule/project.md` |
| 基线规范 | `agent-rule/specs/<capability>/spec.md`（33 个能力，自 `openspec/` 整体迁移） |
| 活跃变更 | `agent-rule/changes/<id>/` |
| 归档 | `agent-rule/archive/`；迁移前历史在 `agent-rule/archive/legacy-pre-oar/` |

超快开发回路（默认路径，禁止写文书）：

```powershell
oar start <id> --capability <cap> --scope "crates/wang-aot/src/**"
# 写代码 + 跑门禁
oar ship <id> --fast        # 跑 project.json 的 ship.steps，成功即归档
```

- 只有跨模块、高风险、需要评审备选方案时才 `oar propose --full`；其余一律 `start`。
- `oar graph --strict` 用于并行车道，先声明 `--scope`，冲突在动手前暴露。
- CI 检查：`oar sync --check`、`oar validate --all`、`oar graph --strict`、`oar doctor`。
- 旧的 `openspec/` 已删除，代码与文档中的路径全部改为 `agent-rule/`。

---

## 2. 语言面：所有功能正常（2.0 硬门禁）

定义：“正常”= 解释器、native AOT、`.wanglib`、Wasm 四个后端同语义，且 `wang test . --native` 与 `wang test .` 的 passed 数一致、**0 unsupported、0 skipped（除显式平台跳过）**。

当前缺口（2026-12-09）：`fs` 沙箱面、`os` 环境面、`reflect.new`、`net.tcp_connect` 四个文件在 AOT 未落地。2.0 前必须清零。

| 门禁 | 标准 |
| --- | --- |
| F1 | native 与解释器测试文件集合完全一致，`N passed, 0 unsupported` |
| F2 | 每个内建函数在 AOT 有实现或显式 `E_AOT_UNSUPPORTED`，禁止运行期静默返回 0 |
| F3 | 语义差异清单只允许“设计差异”（如后端不支持的平台原语），写进文档并有人签字 |
| F4 | 标准库公开 API 100% 有测试，AOT 与解释器输出逐字节一致 |

---

## 3. 加密库：对标 Go `crypto/*`

目标不是“有几个哈希函数”，而是**Go 标准库同构的 API + 同等级算法覆盖 + 同语义边界**。

命名空间 `crypto.*`，签名与 Go 一一对应（Wang 无 byte 切片，统一用 `byte[]` 视图或 `string` 原始字节，二者互转零拷贝）：

| Go | Wang | 优先级 |
| --- | --- | --- |
| `crypto/sha256` | `crypto.sha256(data) -> byte[]`、`crypto.sha256_hex` | P0（已有） |
| `crypto/sha1` | `crypto.sha1` | P0（已有） |
| `crypto/md5` | `crypto.md5`（仅兼容用途，文档标“不得用于安全”） | P0（已有） |
| `crypto/hmac` | `crypto.hmac_sha256`、`*_hex` | P0（已有） |
| `crypto/aes` + `cipher/gcm` | `crypto.aes_gcm_seal/open(key, nonce, plaintext, aad)` | P0 |
| `crypto/rand` | `crypto.random_bytes(n)`（CSPRNG：BCryptGenRandom / `/dev/urandom` / SecRandomCopyBytes） | P0 |
| `golang.org/x/crypto/pbkdf2` | `crypto.pbkdf2_sha256` | P1（已有） |
| `crypto/ed25519` | `crypto.ed25519_keygen/sign/verify` | P1 |
| `crypto/ecdsa` + `elliptic` | `crypto.ecdsa_p256_*` | P1 |
| `crypto/rsa` | `crypto.rsa_*`（PKCS#1 v1.5 + PSS） | P2 |
| `crypto/x509` | `crypto.x509_parse/verify`（链校验，需要 DER 解析） | P2 |
| `crypto/subtle` | `crypto.constant_time_eq` | P0 |
| `x/crypto/chacha20poly1305` | `crypto.chacha20poly1305_*` | P2 |
| `x/crypto/bcrypt` / `argon2` | `crypto.bcrypt_*`、`crypto.argon2id_*` | P2 |

约束：

- **纯自研实现或系统 CSPRNG，不引入 OpenSSL/mbedTLS 依赖**（保持 `build-bin` 零第三方 C 库、单文件产物）。
- 所有算法必须在 freestanding AOT 切片可用（无 libc 依赖，自带内存管理）。
- 测试用 Go 生成的 NIST/RFC 向量（`testdata/crypto/*.json`），解释器与 AOT 跑同一份向量，逐字节比对。
- 恒定时间比较、密钥不清洗不落盘、错误信息不泄露中间值，写进规格。

---

## 4. 模块裁切：C# IL Linker / NativeAOT trimming 同款

目标：`wang build --trim` 产出只含可达代码的二进制，桌面宠物级小工具能压到 **≤ 1.5 MB**。

模型：

1. **静态可达性**：从 `main`、`@export`、注册的插件入口出发，沿调用图 + 类型引用 + 注解引用求闭包。已有 `collect_calls_expr` 可达集与 `Build::prune_modules` 接口是起点。
2. **根集合声明**：`@root` 注解 / `wang.toml` 的 `[trim] roots = ["mod.fn"]`；反射、插件、序列化入口必须显式标根。
3. **反射安全**：`reflect.new("Name")` 无法静态解析时，`--trim` 必须报 `E_TRIM_REFLECTION`（带 span 与候选类型列表），禁止运行期拿到空对象。C# 的 `DynamicallyAccessedMembers` / `rd.xml` 等价物：`@keep(type)`、`@keepmembers(...)`。
4. **产物验证**：`wang build --trim` 后跑 `wang trim report --json`，列出保留/剔除的函数、类型、字符串；AOT 产物符号表必须与报告一致（防止“报告说剔了、二进制里还在”）。
5. **增量裁切**：`--trim=aggressive` 额外剔除未使用的内建实现（如整个 `crypto` 命名空间），保留表写进 `wang.pack.json`。

门禁：`hello` 裁切后 ≤ 0.15 MB（当前基线），带 `json`+`http` 的 CLI 裁切后 ≤ 2 MB；裁切与不裁切输出必须逐字节一致；裁切后二进制不得含有被剔除符号名（`strings` 校验）。

---

## 5. 无 GC 模式：为引擎准备的确定性内存

设计细则见 [`docs/ownership-model.md`](./docs/ownership-model.md)；契约见 `agent-rule/specs/gc-free-mode/spec.md` N1–N9。

一句话模型：**单一所有者 + 参数默认借用 + 借用不跨语句 + arena 作用域**。不引入 Rust 的生命周期标注与 `&`/`&mut` 语法噪音，规则只有 5 条。

状态：`wang check --ownership` v0 已落地（`E_MOVE_USE` + CLI 测试）；`take`/`var`/`clone`、arena 运行时、`E_ALLOC_IN_NOGC` 为 `[planned]`。

引擎不能接受“某帧 GC 跑了 8 ms”。方案是**双模式同语义**：

| 模式 | 语法 / 开关 | 语义 |
| --- | --- | --- |
| 托管（默认） | 无 | 引用计数即时回收，无收集器；环为设计内泄漏（现状） |
| 无 GC | `--gc=off` 或模块级 `#nogc` | 所有堆对象进入 **arena**，按作用域/帧批量释放；禁止 `Rc` 语义的隐式克隆逃逸 |
| 手动 | `@manual` 函数 / `arena { }` 块 | 显式 `arena.alloc/free`，生命周期由作用域界定 |

设计要求：

- **零隐式分配**：`--gc=off` 下字符串拼接、容器扩容、闭包捕获必须走调用方提供的 arena 或预分配缓冲；无法证明时编译期报 `E_ALLOC_IN_NOGC`（不是运行期 panic）。
- **值语义优先**：引擎热路径用 `struct`（值类型）+ `Span<T>` 式切片视图，避免堆。
- **确定性**：同一输入逐帧内存曲线一致；提供 `wang bench --alloc` 输出每帧分配字节数。
- **逃生舱**：`@gc` 函数可显式回到托管模式（UI/编辑器层），边界处做 arena → GC 的深拷贝转换。
- **门禁**：一个 10 万实体、每帧 1 万次更新的基准，`--gc=off` 下 p99 帧时间 ≤ 托管模式 50%，且无 GC 停顿（`gc.collect` 调用次数为 0）。

---

## 6. DLL import：直接感知 Windows API

语法（`extern` 已有基础，2.0 补 DLL 绑定与类型映射）：

```wang
extern "user32.dll" {
    fn MessageBoxW(hwnd: void*, text: string, caption: string, flags: int) -> int;
    fn SetLayeredWindowAttributes(hwnd: void*, key: int, alpha: byte, flags: int) -> bool;
}
extern "dwmapi.dll" fn DwmExtendFrameIntoClientArea(hwnd: void*, margins: void*) -> int;
```

要求：

- **类型映射表**：`string` ↔ `LPCWSTR`（UTF-16 自动转换）、`string` ↔ `LPCSTR`（`@ansi` 注解）、`void*` ↔ `HANDLE`、`struct` ↔ `#[repr(C)]` 布局（字段对齐按 C ABI 计算）、回调 ↔ 函数指针（`fn(...) -> ...` 值）。
- **调用约定**：x64 统一，x86 支持 `@stdcall` / `@cdecl`；ARM64 走平台 ABI。
- **加载策略**：默认 `LoadLibraryW` + `GetProcAddress` 惰性解析（缺函数在首次调用时报错，不炸启动）；`@static` 生成导入表（PE `.idata`），自研链接器已支持。
- **AOT 与解释器同语义**：解释器用 `libloading`，AOT 用自研 PE 链接器写导入表，两边都跑同一套 `dllimport` 测试。
- **桌面宠物一等场景**：透明分层窗口、点击穿透（`WS_EX_TRANSPARENT`）、置顶、托盘、全局热键、DWM 阴影、Per-Monitor DPI。这些直接写进 `examples/desktop_pet.wang` 冒烟。

安全边界：DLL 调用标注为 `unsafe`（`extern` 块默认 unsafe）；沙箱/模块裁切下未声明的 DLL 不得加载。

---

## 7. BlackEngine：引擎本体

**当前状态（2026-12-10）**：仓库已落地在 `C:\Users\14170\Desktop\Code\neko233-Projects\BlackEngine`（首次提交 `BlackEngine@e53e5eb`，已推送至公开远端 `github.com/neko233-com/BlackEngine`，默认分支 `master`），含纯 Wang kernel 骨架——固定步长调度、`Vec3/Transform/Entity/Camera`、层可见性 + near/far 剔除的 draw 列表、3 个 `@test`；`wang run` 与 `wang build-bin --backend native --no-plugins` 输出逐字节一致。渲染后端、资源管线、宿主窗口仍是 `[planned]`，见该仓 `docs/architecture.md`。

| 项 | 决定 |
| --- | --- |
| 仓库 | `github.com/neko233-com/BlackEngine`，**独立 Git 仓库，不是 submodule**；wang 仓库只通过 `wang.toml` 的 `git + tag` 依赖消费 |
| 缩写 | `be`（CLI：`be build` / `be run` / `be pack`） |
| 语言 | Wang 2.0（`--gc=off` 热路径 + 托管编辑器层） |
| 竞品 | Unity 7 URP 管线：RenderGraph、SRP Batcher 级合批、后处理栈、Shader Graph 对等能力 |
| 包袱 | **零 Unity 遗产**：没有 GameObject / MonoBehaviour / Prefab 概念，纯 ECS + 数据驱动 + 显式生命周期 |
| 平台 | PC：Windows x64/ARM64、macOS x64/ARM64、Linux x64/ARM64；移动：iOS（arm64）、Android（arm64-v8a） |
| 渲染后端 | 先 Vulkan + D3D12 + Metal（各平台原生），OpenGL ES 3.1 兜底 Android 低端机 |
| 编辑器 | 独立进程，Wang + 托管 GC；运行时无编辑器代码（裁切保证） |

架构约束：

1. **ECS 是唯一对象模型**：组件是 `struct`（POD，arena 分配），系统是纯函数，帧内零堆分配。
2. **渲染图**：`RenderGraph` 声明 pass 与资源依赖，自动 barrier 与 transient 资源池；对标 URP 的 `ScriptableRendererFeature` 用 Wang 注解注册。
3. **Shader**：Wang 子集编译为 SPIR-V / DXIL / MSL（`be shader build`），先支持 PBR + 后处理，不做可视化节点图（2.x）。
4. **资源管线**：`be import` 把 FBX/glTF/PNG/WAV 转成内部格式（`.bepack`），带哈希与引用计数，运行时 mmap 加载。
5. **热更**：见 §8。
6. **打包**：`be pack --target windows|macos|linux|ios|android`，单命令出可分发产物；iOS 出 Xcode 工程（不代签名），Android 出 APK/AAB（内置 Gradle 模板）。

---

## 8. HybridCLR 式热更：靠语言本身

Unity 的痛点是 IL2CPP AOT 之后无法热更，HybridCLR 用“AOT + 解释器桥”打补丁。Wang 天然具备同一套能力，且不需要第三方：

- **双执行形态**：同一份 `.wang` 既可 AOT 编译进主包，也可作为 `.wanglib` 由内嵌 VM 解释执行。
- **热更单元**：`hot var` + 模块级替换（已实现字段级迁移），2.0 补**函数级替换**：被替换函数在活跃帧退出后切到新实现，签名不兼容则拒绝装载并回滚。
- **AOT ↔ 解释器互调**：AOT 代码调用热更模块函数走统一 `wang_embed_call` ABI；热更模块回调 AOT 走函数指针表。iOS 无 JIT，解释执行合法；Android 可选 AOT 新模块（`be hotfix --aot`）。
- **合规**：不上架热更逻辑代码？—— 只热更业务脚本层，引擎核心与渲染不热更；iOS 走解释器，符合 App Store 3.3.2 对解释型脚本的例外条款（可执行代码随包分发）。
- **门禁**：v1→v2 改函数体、加函数、加字段、删字段，进程不重启、状态保留、并发请求零中断（沿用现有 298 并发用例）。

---

## 9. 里程碑

| 里程碑 | 内容 | 退出条件 |
| --- | --- | --- |
| M0（1.x 收尾） | 清零 4 个 unsupported；OAR 流程跑顺；文档同步 | `wang test . --native` = 与解释器同集合，0 unsupported |
| M1 语言完备 | Go 对等加密 P0/P1；模块裁切；DLL import 类型映射 | 向量测试全过；`--trim` 产物符号校验通过；`desktop_pet.wang` 冒烟 |
| M2 无 GC | `--gc=off` + arena + 零隐式分配检查 | 帧时间/分配基准达标；引擎 demo 连续跑 1 小时无增长 |
| M3 BlackEngine 骨架 | 窗口/输入/ECS/RenderGraph/资源管线，PC 三平台 | `be run` 跑通 10 万实体场景；URP 对等 demo 截图 |
| M4 跨端 | iOS/Android 打包 + 移动渲染路径 | 真机 60 FPS；`be pack` 出 APK/Xcode 工程 |
| M5 热更 + 上线 | 函数级热更、插件市场、崩溃上报 | 线上灰度热更演练通过 |

依赖顺序：M1 → M2 必须先行，否则 M3 的 ECS 会被 GC 停顿拖死。M3 与 M4 可并行。

---

## 10. 风险

| 风险 | 应对 |
| --- | --- |
| 自研链接器/运行时在移动端（Mach-O/ELF arm64）不成熟 | 先 PC 三平台跑通，移动端复用 AOT 后端 + 平台打包器；实在不行 iOS 走 `wang_host` 嵌入模式 |
| Shader 编译器工作量被低估 | 2.x 先只做 PBR + 后处理固定管线，节点图延后 |
| `--gc=off` 语义约束太严导致写法反直觉 | 提供 arena 预分配糖 + 编译期诊断，先在引擎模块试点再推广 |
| 裁切误删反射入口 | 强制 `@keep` + `E_TRIM_REFLECTION` 编译期报错，运行时兜底断言 |
| 与并行 agent 的工作树冲突 | 所有变更走 `oar start --scope`，提交前 `oar graph --strict` |

---

## 11. 不做的事（2.0 之前）

- 不做通用 GUI 框架、不做 Web 前端替代品；
- 不做完整 IL/CLR 兼容层；
- 不为了“看起来全”而实现无人使用的标准库（每个新 API 必须有引擎内真实调用点或测试）；
- 不在 2.0 前引入外部 C/C++ 第三方运行时依赖。
