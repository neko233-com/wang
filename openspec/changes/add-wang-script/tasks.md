## 1. 开发
- [x] 1.1 脚本解析、加载、模块策略、格式化
- [x] 1.2 CLI 代码、文件、stdin、按行处理、诊断
- [x] 1.3 添加脚本示例、用户文档、编辑器边界和真实采用准备

## 2. 验证
- [x] 2.1 CLI 正反例、Rust、Wang、原生及规格门禁

## 3. 本地验证记录
- Windows x64：cargo check --workspace --locked、cargo test --workspace --locked（251 通过，其中脚本集成 45；含单条万行管道）。
- Debug 与 Release：解释器 11,175 通过、1 跳过、0 失败；native 11,175 通过、0 失败、0 不支持。脚本入口仅解释执行，native 数据为原有 Wang 测试回归。
- wang format . --check、tour 的解释器/C++/wanglib 输出比对、OpenSpec 严格校验通过。未执行三平台发布或提交上游 PR。
