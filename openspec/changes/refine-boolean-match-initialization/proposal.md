## Why

`match` 只会求值匹配的守卫和胜出分支。初始化检查却把不可能执行的分支也当成读取，误报 `E_GLOBAL_INIT_ORDER`。例如下式中的 `later` 是同文件稍后声明的 `memview`，这里应正常得到 7：

```wang
let size: int32 = match (true) {
    false if (later.Len() > 0) => later.Len(),
    _ => 7,
};
let later: memview = b"wang".View();
```

## What Changes

- 在全局初始化检查及其已解析同步调用中，按源码顺序跟踪布尔匹配仍可达到的值。
- 保留可达读取的错误码、根位置及相关声明信息。即使运行时不选中，所有分支仍须满足类型和覆盖规则。

## Capabilities

### Modified Capabilities

- `language-core`: 完善布尔匹配的全局初始化读取判定。

## Impact

只改 `checker/initialization.rs` 的读取扫描；新增 Wang 正例和 Rust 回归用例。不改语法、运行时、原生降级、归档格式、保留分析或编辑器接口。
