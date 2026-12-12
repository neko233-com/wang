# stdlib-serialization — JSON / YAML 标准库

## Purpose

> 范围：`json` 命名空间函数、json 值方法、`yaml` 命名空间函数，值模型共享与路径语义。
> 不含：Wang 原生容器 `List/Map/Set/Queue` 的方法（见 [`../type-system-generics/spec.md`](../type-system-generics/spec.md)）、运行时值表示（见 [`../interpreter/spec.md`](../interpreter/spec.md) R2）。
> 实现：`crates/wang-core/src/builtins.rs`、`crates/wang-core/src/value.rs`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-json-free-api | `json.*` 自由函数全表 | [implemented] |
| R2-json-methods | json 值方法全表 | [implemented] |
| R3-parse-diagnostics | 非法输入诊断 | [implemented] |
| R4-json-path | 路径表达式语义 | [implemented] |
| R5-coerce | `as_i64/as_f64/as_bool/as_string` 转换规则 | [implemented] |
| R6-yaml | `Yaml.Parse` / `Yaml.Stringify` 与共享值模型 | [implemented] |
| R7-ordering | 序列化与容器顺序 | [partial] |

---

## Requirements

### Requirement: R1-json-free-api — `json.*` 自由函数全表 [implemented]

内置函数 MUST 经 `json` 命名空间调用，不需要 import；共 23 个：

#### Scenario: R1-json-free-api 场景
- **Given** `let doc = Json.Parse(r#"{"name":"wang","stars":5}"#);`，**When** 运行 `examples\tour.wang`，**Then** 输出 `json name=wang stars=5`。

#### Scenario: 缩进序列化
- **WHEN** 解释器和 Windows x64 Cranelift 将包含嵌套数组的 JSON 传给 `Json.Pretty`
- **THEN** 两端均以两个空格缩进、保留空数组的单行表示，重新解析后结构不变

**R1-json-free-api 约束与验证依据**

| 分组 | 函数 |
|---|---|
| 解析/序列化 | `Json.Parse`、`Json.Stringify`、`Json.Pretty` |
| 构造 | `Json.Object`、`Json.Array`、`Json.Null`、`Json.FromI64`、`Json.FromF64`、`Json.FromBool`、`Json.FromString` |
| 读取 | `Json.AsI64`、`Json.AsF64`、`Json.AsBool`、`Json.AsString`、`Json.Get`、`Json.Has`、`Json.Len`、`Json.Keys`、`Json.Type` |
| 变更 | `Json.Set`、`Json.Push`、`Json.Put`、`Json.Remove` |

- 依据：`crates/wang-core/src/builtins.rs`（`call_builtin` 的 `json.*` 分派臂）
- 约束 1：`Json.Parse` 输入 `string`，返回 `Value::Json(Rc<RefCell<JsonValue>>)`；入参非 json 报 `` `expected `json`, found `{type}` ``。
- 约束 2：`Json.Push` 仅接受数组（否则 `Json.Push requires an array`）；`Json.Put` 仅接受对象（否则 `Json.Put requires an object`）；`Json.Len` 对数组/对象/字符串分别取元素数/键数/字符数；`Json.Type` 返回 `object/array/string/number/bool/null` 文本。

### Requirement: R2-json-methods — json 值方法全表 [implemented]

json 值 MUST 支持 15 个方法，作为自由函数的接收者别名：`stringify`、`pretty`、`get`、`has`、`set`、`push`、`put`、`remove`、`as_string`、`as_i64`、`as_f64`、`as_bool`、`type_name`（等价 `Json.Type`）、`len`、`keys`。

- 依据：`builtins.rs::call_json_method`
- 约束 1：方法 `get` / `has` 未命中路径时返回 `Null` / `false`，不抛错；未列出的方法名 MUST 报 `json has no method \`{name}\``。
- 约束 2：`set` / `push` / `put` / `remove` 原地修改接收者的 `RefCell<JsonValue>`；同一 json 句柄的别名修改互相可见（句柄共享，见 R7）。

#### Scenario: R2-json-methods 场景
- **Given** `let doc = Json.Parse(r#"{"ok":true}"#);`，**When** 调用 `doc.get("ok").as_bool()`，**Then** 得到 `true`。

### Requirement: R3-parse-diagnostics — 非法输入诊断 [implemented]

`Json.Parse` 对非法 JSON MUST 报 `invalid json: {serde 原因}`；`Yaml.Parse` 报 `invalid yaml: {原因}`，YAML→JSON 转换失败报 `cannot convert yaml: {原因}`；序列化失败报 `cannot serialize json: {原因}` / `cannot serialize yaml: {原因}`。诊断 MUST 携带源码 span 与调用栈 note（见 [`../interpreter/spec.md`](../interpreter/spec.md) R4），解析失败不产生部分写入的 json 值。

- 依据：`builtins.rs` 各解析臂的 `map_err`

#### Scenario: R3-parse-diagnostics 场景
- **Given** `Json.Parse(r#"{"a":}"#)`，**When** 求值，**Then** 诊断以 `invalid json:` 开头并给出 serde 解析位置原因。

### Requirement: R4-json-path — 路径表达式语义 [implemented]

`Json.Get` / `has` / `set` / `remove` 的路径参数 MUST 由 `parse_json_path` 解析：`.` 分段取对象键，`[index]` 取下标；按解释器现状，仅最后一个未被分隔符截断的纯数字段解析为下标；其它键按文本匹配。

- 依据：`builtins.rs::parse_json_path`、`json_get`、`json_set`、`json_remove`
- 约束 1：`Json.Set` 沿途缺失的对象/数组会被自动补建（对象补 `Object`，数组按下标补 `Null` 填充）。
- 约束 2：`Json.Remove` 不能删除根值（`cannot remove the root json value`）；父级不是对象/数组时报 `json path parent is not an object` / `json array index out of bounds`。
- 约束 3：路径不支持转义点号、引号键名或通配符；含 `.` 的键必须用 `set/put` 整键写入。

#### Scenario: 原生资源清单移除
- **WHEN** 在解释器和 Windows x64 Cranelift 中访问 `packages.demo`、含 null 的数组元素或不存在的中间路径
- **THEN** `Json.Has` 必须按路径判断（存在的 null 仍为真）；`Json.Remove` 删除目标键或下标并保留其它条目，缺失中间路径不改变原值，根值删除、错误父类型和末段数组越界须报错。

#### Scenario: R4-json-path 场景
- **Given** `let d = Json.Parse(r#"{"a":{"b":[10,20]}}"#);`，**When** `Json.Get(d, "a.b[1]")`，**Then** 得到 `20`。
- **Given** 路径不存在 `Json.Get(d, "x.y")`，**When** 求值，**Then** 返回 json `null`；`Json.Has(d, "x.y")` 返回 `false`。

### Requirement: R5-coerce — `as_i64/as_f64/as_bool/as_string` 转换规则 [implemented]

JSON 标量转换 MUST 按下表区分允许的输入与拒绝行为。

#### Scenario: R5-coerce 场景
- **Given** `Json.Parse(r#""42""#)`，**When** `Json.AsI64(...)`，**Then** 返回 `42`（字符串可解析）。
- **Given** `Json.Parse(r#""abc""#)`，**When** `Json.AsI64(...)`，**Then** 诊断含 `cannot parse \`abc\` as i64`。

**R5-coerce 约束与验证依据**

| 函数 | 接受 | 拒绝行为 |
|---|---|---|
| `Json.AsI64` | 整数；浮点截断为 i64；字符串去空白后解析 i64 | 非数字 → `json value is not a number`；字符串解析失败 → `cannot parse \`{s}\` as i64` |
| `Json.AsF64` | 浮点；整数；字符串去空白后解析 f64 | 非数字 → `json value is not a number` |
| `Json.AsBool` | 布尔；整数 0/1 回退 | 其它 → `json value is not a bool` |
| `Json.AsString` | 字符串原样；`null` → 空串；布尔/数字按文本；对象/数组回退紧凑 JSON 文本 | 不报错 |

- 依据：`builtins.rs` 的 `as_i64/as_f64/as_bool/as_string` 臂
- 约束：转换失败 MUST 是运行期错误而非返回默认零值；`as_i64` 浮点截断不定义舍入方向（直接 `as i64`）。

### Requirement: R6-yaml — `Yaml.Parse` / `Yaml.Stringify` 与共享值模型 [implemented]

YAML MUST 先解析为 `serde_yaml::Value`，再转换为 `serde_json::Value` 后以 `Value::Json` 进入 Wang；`Yaml.Stringify` 直接对同一 json 值序列化为 YAML 文本。YAML 与 JSON 共用同一值模型，`json.*` 函数与方法 MUST 可直接作用于 `Yaml.Parse` 的结果；YAML 独有标签/复数文档当前不支持（单文档）。

- 依据：`builtins.rs` 的 `Yaml.Parse`（`serde_yaml::from_str` → `serde_json::to_value`）与 `Yaml.Stringify`（`serde_yaml::to_string`）

#### Scenario: R6-yaml 场景
- **Given** `let cfg = Yaml.Parse("engine: wang\nhot: true\n");`，**When** 运行 `examples\tour.wang`，**Then** 输出 `yaml engine=wang`；`cfg.get("engine").as_string()` 返回 `wang`。

### Requirement: R7-ordering — 序列化与容器顺序 [partial]

Wang 原生 `Map` 以 `Vec<(Value, Value)>` 存储，MUST 保持插入顺序；json 对象底层为 serde_json `Map`，当前未启用 `preserve_order` 特性，对象键按字典序排列，不保留书写顺序。

- 依据：`value.rs::Value::Map`（`Rc<RefCell<Vec<(Value, Value)>>>`）；`Cargo.toml`（`serde_json = "1"`，无 `preserve_order`）
- 约束 1（残缺）：依赖键序的契约（确定性 diff、行内序列化比对）在 json 对象上不成立；保序输出方案（启用 `preserve_order` 或 Wang 层 `Map` 中转）属 [planned] 变更。
- 约束 2：json 值句柄共享 `Rc<RefCell<JsonValue>>`，赋值与传参共享同一可变对象，不做深拷贝（与 [`../gc-memory/spec.md`](../gc-memory/spec.md) 的值语义一致）。

#### Scenario: R7-ordering 场景
- **Given** 对象 `{"b":1,"a":2}` 经 `Json.Parse` 后 `Json.Stringify`，**When** 输出，**Then** 键序为字典序（`a` 在前），而非书写顺序；Wang `Map.New()` 依次 `set("b",1)`、`set("a",2)` 后 `keys` 为插入序 `b, a`。
