# JSON

内置 `json` 命名空间。规格见 `openspec/specs/json-order/spec.md`。

## 现状（本轮）

- 旧 `json.*` 内建仍走 `serde_json::Value`：对象在解析期进入 `BTreeMap`，按键排序，**不保留插入序**。本轮未改动旧路径，既有日志 fixture 哈希不变。
- 新增独立保序模型 `wang_core::json_order::WangJson`（`crates/wang-core/src/json_order.rs`）：对象载荷为 `Vec<(String, WangJson)>`，`keys()` 按插入序返回，`stringify` 按插入序输出。

## 序列化口径（三端共用目标）

- 字符串转义：`"` `\` `\n` `\t` `\r`；其余控制字符 `< 0x20` → `\u00XX`；非 ASCII 原样 UTF-8 不转义。
- 数字：`Int` 整数字面量无小数点；`Float` 最短往返表示。
- 往返幂等：`stringify(parse(text))` 规范化后再 parse、再 stringify 一致。

## 三端对齐状态

| 后端 | 有序容器 | parse 保序 | keys 插入序 | stringify 口径 |
|---|---|---|---|---|
| 解释器 | [implemented] | [implemented] | [implemented] | [implemented] |
| wang2cpp | [blocked] 仍 `std::map` 排序 | [blocked] | [blocked] | [blocked] |
| Cranelift native | [blocked] `WangMap.entries[]` 已保序，待接同一 ABI | [blocked] | [blocked] | [blocked] |

三端 `stringify` 逐字节比对（`scripts/json-parity.ps1`）属后续步骤，本轮未落地。

## 未接入语言内建

`WangJson` 当前是 Rust 侧独立模块，经 `crates/wang-core/tests/json_order.rs` 集成测试验证；尚未暴露为 Wang 语言的 `json.order.*` 调用面。

## 嵌套资源清单

在解释器与 Windows x64 Cranelift 中，用 `Json.Has(doc, "packages.demo")` 判断条目，含 null 的键仍存在。`Json.Remove(doc, "packages.demo")` 原位删除，缺失中间键不改变原值。数组下标用 `[n]`；末段下标越界、父类型不正确或删除根值会报错。路径不转义点号，不能把含点的包名当成单个路径段。此项不改变对象键排序。复验：`wang test tests/player-math.test.wang` 和同命令加 `--native`。
