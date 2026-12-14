## Why
读取器丢弃目标信息且宿主监听线程超过 VM 生命周期。

## What Changes
宿主按目标装载，拒绝不匹配或包含原生调用的移动模块；监听随入口退出。

## Capabilities
### Modified Capabilities
- `mobile-hot-update`: 宿主按目标装载，拒绝不匹配或包含原生调用的移动模块；监听随入口退出。

## Impact
wanglib 把头部校验与程序重建分开，物理移动目标的通用读取同样受限；wang-host 的文件监听使用作用域线程和退出通知。
