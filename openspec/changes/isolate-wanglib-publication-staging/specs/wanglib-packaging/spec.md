## MODIFIED Requirements

### Requirement: R3-package-layout — `.wanglib` 源码归档结构 [implemented]

`.wanglib` 文件 MUST 以魔数 `WANGLIB\x01` 开头，其后为 JSON 头；头内至少包含格式标识、ABI 版本、包名、版本、入口、模块文件表、链接表、所需模块集合与打包策略快照。

#### Scenario: R3-package-layout 场景
- **Given** 一个 `.wanglib` 文件，**When** 目标装载器打开并读头，**Then** 可读出包名、版本、入口、模块源码与链接表；缺字段或魔数错误 MUST 判定为包损坏。
- **Given** 包内 `import plugin;` 引用 git tag 依赖，**When** 执行 `wang build-lib <pkg> -o out/app.wanglib` 后 `wang run out\app.wanglib`，**Then** 输出 `plugin-v1`；`wang build <pkg>` 的原生产物运行结果一致。

**R3-package-layout 约束与验证依据**

- 依据：`wanglib.rs::LibHeader` / `LibFile` / `LibLink` / `pack`
- 约束 1：头字段：`format = "wanglib/1"`、`abi: u32`（`ABI_VERSION = 2`）、`name`、`version`、`entry`、`files: [{ name, source }]`、`links: [{ from, package, to }]`、`required: [String]`（所需模块集合）、`policy: ModulePolicy`（打包工程 `[modules]` 策略快照，空策略=unrestricted）。
- 约束 1a：ABI 2 增加 `required` / `policy` 字段；ABI 1 归档装载时显式拒绝。装载前 capability 校验见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md) R14。
- 约束 2：`files` 保存各模块源码文本；`links` 记录包导入别名到模块的映射，供装载时重建模块链接。
- 约束 3：每个打包操作先独占创建同目录的临时文件，完整写入并刷新后再原子 rename。失败只能清理自身的临时文件，不得改动旧产物或既有兄弟文件。
- 约束 4：当前头内无独立"注解元数据区"——注解元数据随源码解析后由反射提供（见 [`../annotations-reflection/spec.md`](../annotations-reflection/spec.md) R4）；独立元数据区属后续扩展。
- 约束 5：`pack` 同时打包文件 import 与 package 依赖；`links` 记录包导入别名到模块的映射。git tag 依赖端到端已验证：源码 `import plugin;` → `build-lib` → `run` 输出 `plugin-v1`；同包 `build` 原生路径同样通过。
