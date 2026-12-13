## ADDED Requirements

### Requirement: R10-pe-runtime-release — Windows x64 原生链接资产
Windows x64 发布构建 MUST 在当前源码预编译运行时对象后构建正式 CLI，使用这一份 CLI 在打包前强制 native 无插件编译并运行 hello。清单必须含自链运行时的保留与省略数据，不能依赖开发机缓存、VM 降级或额外安装的系统链接器完成用户程序链接。Windows 大小门禁测量实际分发的 wang.exe，不放宽六目标和体积约束。

#### Scenario: 缺少自链资产
- **WHEN** Windows x64 发布产物缺少当前运行时或只产出 VM 包、没有实际省略运行时节
- **THEN** 发布任务失败，不进入打包上传，不使用 Windows ARM64 的交叉编译结果替代。
