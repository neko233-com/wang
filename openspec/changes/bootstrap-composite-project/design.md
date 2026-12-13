## Context
只在 Wang 写成的编译器扩展静态子集，不改变 Rust 宿主。

## Decisions
先解析注解组，跳过用例不建立运行边。任务简写复用 Task.Launch。反射走既有类符号和字段槽，配置读取直接构建 JNode。各自按可达 IR 裁剪。

## Risks / Trade-offs
不声称支持运行期任意类加载、任意类型字段写入或完整 YAML。
