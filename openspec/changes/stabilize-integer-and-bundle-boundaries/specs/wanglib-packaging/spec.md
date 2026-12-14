## ADDED Requirements

### Requirement: R8-bundle-staging — 独占暂存文件
VM 打包器 MUST 在目标目录独占创建临时文件，写入成功后才重命名，出错时只清理本次创建的暂存文件。

#### Scenario: 同名不同扩展名并发构建
- **WHEN** 并发打包 app.exe 与 app.bin，且目录已有 app.wangbin.tmp
- **THEN** 两个包各自携带正确的 payload，既有文件不变。

#### Scenario: 目标拒绝替换
- **WHEN** 输出路径为已有目录
- **THEN** 打包失败，原目录不变且不遗留暂存文件。
