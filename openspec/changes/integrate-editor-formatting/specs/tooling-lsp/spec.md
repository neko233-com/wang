## MODIFIED Requirements

### Requirement: R3-editor-extension — VSCode 高亮与语言配置 [implemented]

`editors/vscode` MUST 注册语言 id `wang`、扩展名 `.wang`、TextMate `source.wang` 与语言配置；可信工作区格式化 SHALL 优先调用 `wang format`，未配置且找不到 CLI 时复用内嵌 R5 实现，不启动 LSP。

#### Scenario: R3-editor-extension 场景
- **Given** 在 VSCode 安装该扩展并打开 `.wang` 文件，**When** 编辑器识别语言，**Then** 按 TextMate 语法着色；不启动任何 LSP 进程。

#### Scenario: 文档格式化
- **Given** 未保存的合法 Wang 文档，**When** 执行 Format Document，**Then** 返回与 CLI 一致的文档编辑，不直接覆盖用户文件。

## ADDED Requirements

### Requirement: R6-editor-packages — 多编辑器插件 [partial]

插件 SHALL 优先支持 Rider，并为 IntelliJ IDEA、OpenIDEA、VS Code 提供各宿主可识别的包。格式化 MUST 遵循 R5，不得在失败或结果过期时覆盖编辑。构建 MUST 统一使用 Wang 工作区版本，遵循 distribution R7，不自动公开发布。

#### Scenario: 本地构建
- **Given** 所需 SDK，**When** 打包成功，**Then** 生成 JetBrains ZIP、OpenIDEA 独立包、VSIX 和匹配 JetBrains 包的更新索引。

#### Scenario: 无效输入
- **Given** 不可解析的源码，**When** 请求格式化，**Then** 保留原文并报告错误。

### Requirement: R7-editor-symbols — 单文档符号服务 [partial]

Wang MUST 通过共享 AST 分析为 Rider / IDEA、VS Code、OpenIDEA 与 TypeScript 提供单文档符号查询。位置为零基 UTF-16 偏移。重命名仅允许局部、参数、循环变量，必须解析插值并保护作用域、同名遮蔽和冲突。无效输入或未知接收者不得猜测跳转。跨模块索引、完整 LSP 和项目级重构为 [planned]。

#### Scenario: 编辑器符号协议
- **Given** 以 stdin 传入合法源码，**When** 运行 `wang editor --offset N`，**Then** 输出由制表符分隔的种类、名称、声明与引用 UTF-16 起点，找不到则报错。不执行源码，不装载依赖。

#### Scenario: 重命名
- **Given** 存在两个同名局部变量的不同作用域，**When** 使用 `--rename NAME` 检查候选名，**Then** 成功只返回当前符号位置，保留其他作用域、注释和普通字符串，非法或已占用名称返回非零。
