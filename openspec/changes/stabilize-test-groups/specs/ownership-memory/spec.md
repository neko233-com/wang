## ADDED Requirements

### Requirement: R8-native-handles — Windows x64 整数所有权句柄
原生后端 SHALL 为局部整数 rc、arc、weak 与帧句柄生成正常离开作用域、循环跳转和返回的释放操作。任务传参 MUST 在派发前保留 arc，任务结束后释放。失效 weak 不得复活，帧结束后不得读悬空数据。

#### Scenario: 循环与任务
- **WHEN** 循环克隆 arc 并结束子作用域，或任务持有跨线程强引用
- **THEN** 各自的局部副本及时释放，原始句柄仍能读到正确值。
