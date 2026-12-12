# Tasks
## 1. 实现
- [x] 1.1 Rider 优先的 JetBrains 插件与 VS Code 格式化
- [x] 1.2 OpenIDEA 独立语言包
- [x] 1.3 版本同步、自动验证、更新索引、文档与 AGENTS 记忆

## 2. 验证
- [x] 2.1 本地构建、CLI 对照、包结构校验
- [x] 2.2 openspec validate --all --strict、cargo check --workspace、cargo test
- [ ] 2.3 各宿主安装、远程 CI 与实际更新链路（发布前）

- [x] 2.4 单文档索引、重命名、TypeScript 与四个 gitlink 验证

## 3. 本地记录

- Windows x64：以 Rider 2026.3.1 (263.8311.205) API 编译，真实 Wang CLI 的 Java 桥接测试、VS Code CLI 测试、OpenIDEA 原生测试与 wasm32-wasip2 构建、TypeScript 严格编译与 Node 加载 Wasm 通过。四种包及 JetBrains 更新索引已生成。
- 共享索引单测覆盖作用域遮蔽、插值、UTF-16、同名字段、前向调用与重命名冲突。Git 子模块为四个独立的 160000 条目。未实测 IDE 界面或自动更新，未发布市场版本。
