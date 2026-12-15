## Context

`checker.rs` 对字符串不提供下标读写。VM 的 `call_string_method` 按 Rust 字符读标量；Win64 走 `wang_str_*` 与 `wang_bytes_op`，有序比较走 `wang_str_cmp`。现有 `native_string_order`、`string_alias`、`checked-unicode-casing`、`text_byte_ingress` 和 `stdlib/tests/utf8` 各负责自己的边界，不把它们的历史通过数算进本组。

## Decisions

- 一个静态 Wang 文件同时提供正常入口和独立拒绝选择器，父测试写死预期字节，不把三份相等输出当唯一判据。用先取快照再双向改写区分共享视图、拷贝切片和不可变文本；变更后的字节仍是合法 UTF-8。
- 两次 `check --json` 只验证字符串下标被拒及源文件 UTF-8 半开位置。运行期异常与检查期拒绝分开。非法解码必须定位到所选字节窗口，三端都不能执行后续打印。缓冲区越界时 VM 报区间与长度，PE 只报统一边界错误，分别核对。
- 归档必须含唯一、与探针逐字相同的模块。删除外部入口源码后，另目录只放此归档，用独立 WANG_HOME 从新进程运行。它是归档 VM，不是 PE。检查清单、原生保留记录与 AMD64 PE 头，直接运行默认产物。每个镜像启动前纳入限时 Windows Job。

## Scope

不承诺字素分段、归一化、显示宽度、区域排序、任意大对象、并发改写缓冲或全部宿主行为。只覆盖小型合法和明确非法输入，应用错误退出不是宿主测试封装的可恢复失败证明。保留 E02 与其他平台的独立门禁。

## Reproduction

在 Windows x64 MSVC 上使用来源匹配的运行时对象，外层限定本组进程树，执行：

```pwsh
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked --offline -j 2 -p wang-cli --test utf8_byte_offsets -- --nocapture --test-threads=1
openspec validate check-string-scalar-contract --strict
openspec validate language-core --type spec --strict
```

预期单一测试：检查期拒绝 2 项；每条执行路径 1 份精确正常输出、18 项严格解码拒绝、5 项边界拒绝。记录实际镜像、归档、标准输出摘要与退出结果；未获得实测前不得计为通过。
