# 标准库函数表

> 源码依据：`crates/wang-core/src/builtins.rs`（`call_builtin` / `call_method` 分派）、`checker.rs`（签名与检查规则）。
> 调用方式：命名空间函数以 `ns.fn(...)` 形式调用，**不需要 import**；容器与字符串方法以 `receiver.method(...)` 调用。
> 配套：[`./language-reference.md`](./language-reference.md) 语法、[`./packages.md`](./packages.md) 包管理。

## 0. 可用性约定

- **native 构建**：`fs` / `net` / `ws` 系列在原生解释器可用；编译到 WebAssembly 运行时这些函数会报 `` `<ns>.<fn>` is not available in the WebAssembly runtime ``。
- `json` 值在运行时是 `Rc<RefCell<serde_json::Value>>`，可经自由函数或值方法两种方式操作。
- 返回列中的 `i64` / `f64` / `bool` / `string` / `json` / `[T]` 对应 [`./language-reference.md`](./language-reference.md) §4 类型表。

## 1. 全局函数（无命名空间前缀）

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `panic` | `msg: string` | `void` | 直接抛出运行时错误 | 用于不可恢复状态 |
| `assert` | `cond: bool` | `void` | 条件为假时报 `assertion failed` | 测试 / 前置条件 |
| `assert_eq` | `a`, `b` | `void` | 两值不等时报 `assertion failed: \`<a>\` != \`<b>\`` | 两侧类型需可比较 |
| `parse_i32` | `s: string` | `i32` | 解析为 32 位有符号整数 | 失败报错 `cannot parse ... as i32`；无 `str.` 前缀 |
| `parse_i64` | `s: string` | `i64` | 解析为 64 位有符号整数 | 失败报错 `cannot parse ... as i64` |
| `parse_f64` | `s: string` | `f64` | 解析为浮点 | 失败报错 `cannot parse ... as f64` |
| `to_string` | `v` | `string` | 把任意值按显示形式转字符串 | 等价调用值的 `display` |

## 2. `io` 输入输出

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `io.print` | `v` | `void` | 输出到标准输出，**不换行** | |
| `io.println` | `v` | `void` | 输出到标准输出，末尾换行 | |
| `io.eprintln` | `v` | `void` | 输出到标准错误，末尾换行 | |
| `io.flush` | — | `void` | 刷新输出缓冲 | |
| `io.read_line` | — | `string` | 读取一行；EOF 返回空串 | |

## 3. `fs` 文件系统（仅 native）

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `fs.read_to_string` | `path: string` | `string` | 整文件读为字符串 | wasm 不可用 |
| `fs.write_string` | `path: string`, `text: string` | `void` | 写字符串到文件 | wasm 不可用 |
| `fs.exists` | `path: string` | `bool` | 路径是否存在 | wasm 不可用 |
| `fs.remove` | `path: string` | `void` | 删除文件；目录递归删除 | wasm 不可用 |
| `fs.create_dir_all` | `path: string` | `void` | 递归创建目录 | wasm 不可用 |
| `fs.list_dir` | `path: string` | `[string]` | 目录条目文件名，已排序 | wasm 不可用 |
| `fs.cwd` | — | `string` | 当前工作目录 | wasm 不可用 |
| `fs.canonicalize` | `path: string` | `string` | 规范化绝对路径 | wasm 不可用 |

## 4. `os` 运行环境

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `os.getenv` | `key: string` | `string` | 读环境变量；未设置返回空串 | |
| `os.args` | — | `[string]` | 命令行参数 | 与 `fn main(args: [string])` 同源 |
| `os.platform` | — | `string` | 操作系统标识（`std::env::consts::OS`） | 如 `windows` / `linux` / `macos` |

## 5. `json`

### 5.1 自由函数

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `json.parse` | `text: string` | `json` | 解析 JSON 文本 | 非法 JSON 报 `invalid json: ...` |
| `json.stringify` | `j: json` | `string` | 压缩序列化为字符串 | |
| `json.pretty` | `j: json` | `string` | 带缩进序列化 | |
| `json.object` | — | `json` | 新建空对象 | |
| `json.array` | — | `json` | 新建空数组 | |
| `json.null` | — | `json` | JSON null 值 | |
| `json.from_i64` | `n: i64` | `json` | 整数包装为 JSON 值 | |
| `json.from_f64` | `n: f64` | `json` | 浮点包装为 JSON 值 | |
| `json.from_bool` | `b: bool` | `json` | 布尔包装为 JSON 值 | |
| `json.from_string` | `s: string` | `json` | 字符串包装为 JSON 值 | |
| `json.as_i64` | `j: json` | `i64` | 取整数；浮点截断，字符串尝试解析 | 非数字报错 |
| `json.as_f64` | `j: json` | `f64` | 取浮点；字符串尝试解析 | 非数字报错 |
| `json.as_bool` | `j: json` | `bool` | 取布尔；整数按非零转换 | 非布尔报错 |
| `json.as_string` | `j: json` | `string` | 取字符串；null 为空串，其他按文本形式 | |
| `json.get` | `j: json`, `path: string` | `json` | 按路径取值，缺失返回 null | 路径支持 `.key` 与 `[idx]` |
| `json.has` | `j: json`, `path: string` | `bool` | 路径是否存在 | |
| `json.set` | `j: json`, `path: string`, `value: json` | `void` | 按路径写值；沿途自动补对象/数组 | |
| `json.push` | `j: json`, `value: json` | `void` | 追加到数组 | 非数组报 `json.push requires an array` |
| `json.put` | `j: json`, `key: string`, `value: json` | `void` | 写入对象键值 | 非对象报 `json.put requires an object` |
| `json.remove` | `j: json`, `path: string` | `void` | 按路径删除 | 根值不可删除 |
| `json.len` | `j: json` | `i64` | 数组长度 / 对象键数 / 字符串字符数 | 其他类型返回 0 |
| `json.keys` | `j: json` | `[string]` | 对象键名；数组返回下标字符串 | |
| `json.type` | `j: json` | `string` | 类型名：`null` `bool` `int` `float` `string` `array` `object` | |

### 5.2 json 值方法

与自由函数等价的链式调用形式。

| 方法 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `stringify` | — | `string` | 同 `json.stringify` |
| `pretty` | — | `string` | 同 `json.pretty` |
| `get` | `path: string` | `json` | 同 `json.get` |
| `has` | `path: string` | `bool` | 同 `json.has` |
| `set` | `path: string`, `value: json` | `void` | 同 `json.set` |
| `push` | `value: json` | `void` | 同 `json.push` |
| `put` | `key: string`, `value: json` | `void` | 同 `json.put` |
| `remove` | `path: string` | `void` | 同 `json.remove` |
| `type_name` | — | `string` | 同 `json.type` |
| `as_string` | — | `string` | 同 `json.as_string` |
| `as_i64` | — | `i64` | 同 `json.as_i64` |
| `as_f64` | — | `f64` | 同 `json.as_f64` |
| `as_bool` | — | `bool` | 同 `json.as_bool` |
| `len` | — | `i64` | 同 `json.len` |
| `keys` | — | `[string]` | 同 `json.keys` |

## 6. `yaml`

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `yaml.parse` | `text: string` | `json` | 解析 YAML；内部先转 serde_yaml 再转 JSON 值 | 非法 YAML 报 `invalid yaml: ...` |
| `yaml.stringify` | `j: json` | `string` | 把 JSON 值序列化为 YAML 文本 | |

## 7. `math`

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `math.pi` | — | `f64` | 圆周率常量 | 无参 |
| `math.abs` | `x: f64` | `f64` | 浮点绝对值 | |
| `math.iabs` | `x: i64` | `i64` | 整数绝对值（wrapping abs） | |
| `math.min` | `a`, `b: f64` | `f64` | 浮点较小值 | |
| `math.max` | `a`, `b: f64` | `f64` | 浮点较大值 | |
| `math.imin` | `a`, `b: i64` | `i64` | 整数较小值 | |
| `math.imax` | `a`, `b: i64` | `i64` | 整数较大值 | |
| `math.floor` | `x: f64` | `f64` | 向下取整 | |
| `math.ceil` | `x: f64` | `f64` | 向上取整 | |
| `math.round` | `x: f64` | `f64` | 四舍五入 | |
| `math.sqrt` | `x: f64` | `f64` | 平方根 | |
| `math.pow` | `a`, `b: f64` | `f64` | `a` 的 `b` 次幂 | |
| `math.exp` | `x: f64` | `f64` | 自然指数 e^x | |
| `math.log` | `x: f64` | `f64` | 自然对数 ln(x) | |
| `math.sin` | `x: f64` | `f64` | 正弦 | |
| `math.cos` | `x: f64` | `f64` | 余弦 | |
| `math.tan` | `x: f64` | `f64` | 正切 | |
| `math.atan2` | `y`, `x: f64` | `f64` | 二象限反正切 | |
| `math.random` | — | `f64` | `[0,1)` 随机浮点 | 与 `random.float` 同源 |

## 8. `time` 与 `random`

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `time.now_ms` | — | `i64` | 当前毫秒时间戳 | |
| `time.sleep_ms` | `ms: i32` | `void` | 阻塞睡眠；负值按 0 处理 | |
| `random.int` | `min`, `max: i32` | `i64` | `[min, max)` 随机整数；`max <= min` 返回 `min` | |
| `random.float` | — | `f64` | `[0,1)` 随机浮点 | |

## 9. `net` 网络（仅 native）

句柄（handle）为整数标识；`net.close` 释放句柄。wasm 运行时整组不可用。

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `net.tcp_listen` | `addr: string` | `i64` | 监听 TCP 地址，返回服务端句柄 | |
| `net.tcp_accept` | `server: i64` | `i64` | 接受连接，返回客户端句柄 | 阻塞 |
| `net.tcp_connect` | `addr: string` | `i64` | 主动连接 TCP 地址，返回句柄 | |
| `net.tcp_send` | `handle: i64`, `data: string` | `i32` | 发送字符串，返回字节数 | |
| `net.tcp_recv` | `handle: i64`, `max: i32` | `string` | 接收最多 `max` 字节 | |
| `net.udp_bind` | `addr: string` | `i64` | 绑定 UDP 地址，返回句柄 | |
| `net.udp_send` | `handle: i64`, `addr: string`, `data: string` | `i32` | 向指定地址发送 UDP 数据 | |
| `net.udp_recv` | `handle: i64`, `max: i32` | `string` | 接收 UDP 数据报 | |
| `net.set_timeout` | `handle: i64`, `ms: i32` | `void` | 为句柄设置超时（毫秒） | |
| `net.local_addr` | `handle: i64` | `string` | 本地地址 | |
| `net.peer_addr` | `handle: i64` | `string` | 对端地址 | |
| `net.close` | `handle: i64` | `void` | 关闭句柄 | |

## 10. `ws` WebSocket（仅 native）

基于 tungstenite；wasm 运行时不可用。

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `ws.connect` | `url: string` | `i64` | 连接 WebSocket 地址，返回句柄 | |
| `ws.send` | `handle: i64`, `data: string` | `void` | 发送文本帧 | |
| `ws.recv` | `handle: i64` | `string` | 接收文本帧 | 阻塞 |
| `ws.close` | `handle: i64` | `void` | 关闭连接 | 同 `net.close` 分派 |

## 11. `reflect` 反射

目标名约定：类型用类型名（`Player`）；方法用 `Class.method`（`Player.heal`）。

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `reflect.type_of` | `value` | `string` | 值的运行时类型名 | |
| `reflect.kind` | `target: string` | `string` | 目标种类：`type` / `method` 等 | |
| `reflect.fields` | `target: string` | `[string]` | 类型字段名数组 | |
| `reflect.field_type` | `target: string`, `field: string` | `string` | 指定字段的类型名 | |
| `reflect.annotations` | `target: string` | `[string]` | 目标挂的注解名数组 | |
| `reflect.has` | `target: string`, `anno: string` | `bool` | 是否存在某注解 | |
| `reflect.get` | `target: string`, `anno: string`, `key: string` | `string` | 取注解命名参数值；位置参数以 `"0"` `"1"` 为键 | |
| `reflect.field_annotations` | `target: string`, `field: string` | `[string]` | 字段级注解名数组 | 源码补充，见 `examples/class.wang` |
| `reflect.field_get` | `target: string`, `field: string`, `anno: string`, `key: string` | `string` | 取字段注解参数值 | 源码补充 |

## 12. 容器构造函数

| 函数 | 返回 | 说明 |
|---|---|---|
| `list.new()` | `List<T>` | 新建空列表 |
| `map.new()` | `Map<K, V>` | 新建空映射 |
| `set.new()` | `Set<T>` | 新建空集合 |
| `queue.new()` | `Queue<T>` | 新建空队列 |

### 12.1 `List<T>` 方法

| 方法 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `len` | — | `i64` | 元素个数 |
| `push` | `v` | `void` | 尾部追加 |
| `pop` | — | `T` | 弹出尾部元素；空列表报错 |
| `insert` | `index: i32`, `v` | `void` | 在下标处插入；越界报错 |
| `remove` | `index: i32` | `T` | 按下标删除并返回；越界报错 |
| `clear` | — | `void` | 清空 |
| `contains` | `v` | `bool` | 是否包含相等元素 |
| `join` | `sep: string` | `string` | 用分隔符拼接各元素显示形式 | 检查器当前仅对 `List<string>` 放行；运行时支持任意元素 display 拼接 |

### 12.2 `Map<K, V>` 方法

| 方法 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `len` | — | `i64` | 键值对数 |
| `set` | `k`, `v` | `void` | 写入键值；存在则覆盖 |
| `get` | `k` | `V` | 取值；键缺失报错 |
| `get_or` | `k`, `fallback` | `V` | 取值；缺失返回 `fallback` |
| `has` | `k` | `bool` | 键是否存在 |
| `remove` | `k` | `V` | 删除并返回值；键缺失报错 |
| `clear` | — | `void` | 清空 |
| `keys` | — | `[K]` | 键数组 |
| `values` | — | `[V]` | 值数组 |

### 12.3 `Set<T>` 方法

| 方法 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `len` | — | `i64` | 元素个数 |
| `add` | `v` | `bool` | 加入元素；已存在返回 `false` |
| `has` | `v` | `bool` | 是否包含 |
| `remove` | `v` | `bool` | 删除元素；不存在返回 `false` |
| `clear` | — | `void` | 清空 |
| `values` | — | `[T]` | 元素数组 |

### 12.4 `Queue<T>` 方法

| 方法 | 参数 | 返回 | 说明 | 别名 |
|---|---|---|---|---|
| `len` | — | `i64` | 元素个数 | |
| `push` | `v` | `void` | 队尾入队 | `enqueue` 同义 |
| `pop` | — | `T` | 队首出队；空队列报错 | `dequeue` 同义 |
| `peek` | — | `T` | 查看队首；空队列报错 | |
| `clear` | — | `void` | 清空 | |

### 12.5 `string` 方法

| 方法 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `len` | — | `i64` | 字符数（按 Unicode 字符计） |
| `contains` | `needle: string` | `bool` | 是否包含子串 |
| `starts_with` | `needle: string` | `bool` | 是否前缀匹配 |
| `ends_with` | `needle: string` | `bool` | 是否后缀匹配 |
| `substr` | `start: i32`, `len: i32` | `string` | 按字符下标截取；负数 / 越界报错 |
| `split` | `sep: string` | `[string]` | 分隔为数组；空串按逐字符拆分 |
| `trim` | — | `string` | 去除首尾空白 |
| `to_upper` | — | `string` | 转大写 |
| `to_lower` | — | `string` | 转小写 |
| `to_int` | — | `i32` | 解析为 i32（同 `parse_i32`） |
| `to_i64` | — | `i64` | 解析为 i64 |
| `to_f64` | — | `f64` | 解析为 f64 |
| `replace` | `from: string`, `to: string` | `string` | 替换全部匹配 |
| `index_of` | `needle: string` | `i64` | 子串首个字符下标；未找到返回 `-1` |

## 13. 组合示例

### 13.1 加载 JSON 配置并回写

```wang
fn main() {
    let text = r#"{"name": "wang", "stars": 5, "tags": ["dev", "game"]}"#;
    let cfg = json.parse(text);

    io.println("name={json.as_string(json.get(cfg, "name"))}");
    io.println("stars={json.as_i64(json.get(cfg, "stars"))}");

    json.put(cfg, "version", json.from_string("0.1.0"));
    json.set(cfg, "stars", json.from_i64(6));

    io.println(json.pretty(cfg));
}
```

### 13.2 读取 YAML 配置并转 JSON 处理

```wang
fn main() {
    let doc = yaml.parse("engine: wang\nhot: true\nratio: 1.5\n");
    io.println("engine={json.as_string(json.get(doc, "engine"))}");
    io.println("ratio={json.as_f64(json.get(doc, "ratio"))}");

    let out = json.object();
    json.put(out, "engine", json.from_string("wang"));
    io.println(yaml.stringify(out));
}
```

### 13.3 TCP echo 服务端骨架（仅 native 构建）

> 依赖 `net.tcp_*`，WebAssembly 运行时不可用。下面骨架只做连接级回显，按接受顺序串行处理；`go` 协程已 `[implemented]`（基础，见 [`./language-reference.md`](./language-reference.md) §12），可后续改为每连接一个 `go` 启动流，但当前骨架未使用。

```wang
fn main() {
    var server: i64 = net.tcp_listen("127.0.0.1:9000");
    io.println("listening on 127.0.0.1:9000");

    var count: i32 = 0;
    while count < 2 {
        var client: i64 = net.tcp_accept(server);
        var data: string = net.tcp_recv(client, 1024);
        net.tcp_send(client, "echo: " + data);
        net.close(client);
        count += 1;
    }

    net.close(server);
}
```

编译检查（不启动监听）：

```text
wang check echo.wang
```
