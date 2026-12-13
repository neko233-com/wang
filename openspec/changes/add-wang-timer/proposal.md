## Why
房间服务需要按截止时间处理断线超时和周期存档。一次卡顿不能触发无限补跑，取消不能让废弃任务占用容量。

## What Changes
增加可独立使用的 heap、依赖 heap 的 timer 和 Wang 房间业务示例。时间与事件执行由业务传入、取出，不引入系统线程。

## Capabilities
### New Capabilities
- stdlib-heap: 稳定最小堆与最大堆、按键改优先级和移除。
- stdlib-timer: 显式时钟、限额派发、周期合并及取消。

## Impact
内置包注册、目录、Wang 源码、文档、示例与回归。无新原语、语法和平台依赖。
