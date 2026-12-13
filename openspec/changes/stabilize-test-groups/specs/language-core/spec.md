## ADDED Requirements

### Requirement: R17-native-globals — 全局槽
Native SHALL 在入口前按 VM 顺序初始化全局槽，同一程序中全局容器只有一份，每个测试重新初始化全局状态。

#### Scenario: 跨函数状态
- **WHEN** 在不同函数中多次修改同一全局变量
- **THEN** 后续读取可观察到累计结果，下一用例不继承。
