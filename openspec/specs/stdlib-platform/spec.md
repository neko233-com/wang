# stdlib-platform — UUID、密码学、压缩与 HTTP 客户端

## Purpose

> 范围：`uuid` / `crypto` / `compress` / `http` 四个内置命名空间的签名、平台边界与验收。
> 实现：`crates/wang-core/src/builtins.rs`、`crates/wang-core/src/checker.rs`、`crates/wang-core/src/codegen.rs`；示例 `examples/stdlib_ext.wang`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-uuid | UUID v4 / v7 | [implemented]（解释器 / wasm） |
| R2-crypto | SHA-256 / SHA-512 / HMAC / PBKDF2 / Base64 / Hex | [implemented]（解释器 / wasm / AOT） |
| R3-compress | gzip / zlib 的 Base64 往返 | [implemented]（解释器 / wasm） |
| R4-http | HTTP/HTTPS 客户端 + 阻塞 HTTP/1.1 服务端 | [implemented]（native 解释器 + AOT http:// 客户端/服务端） |
| R5-boundary | AOT / wasm / native 可用面 | [implemented] |

## Requirements

### Requirement: R1-uuid — UUID v4 / v7 [implemented]

`Uuid.New()` MUST 返回 RFC 4122 v4 UUID；`Uuid.V7()` MUST 返回时间有序 v7 UUID。两者都是 36 字符小写标准格式。

- 依据：`builtins.rs` `"Uuid.New" | "Uuid.V7"`；`checker.rs` 类型 `string`
- 约束：不得返回空串或非 36 字符结果；v4 必须含随机位，v7 必须含毫秒时间前缀。
- 安全边界：解释器随机源是 VM 进程 RNG，AOT 是 `std::mt19937_64`；两者都不是 CSPRNG，不得宣传为密码学安全，安全敏感标识需要后续 CSPRNG 或 `crypto` 方案。

#### Scenario: R1-uuid 场景

- **Given** `Io.Println(Uuid.New());`，**When** `wang run`，**Then** stdout 匹配 `[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}`。
- **Given** `Io.Println(Uuid.V7());`，**When** `wang run`，**Then** 第三段首字符为 `7`。

### Requirement: R2-crypto — 基础密码学原语 [implemented]

`crypto` MUST 提供 `sha256`、`sha512`、`hmac_sha256`、`pbkdf2_sha256`、`base64_encode`、`base64_decode`、`hex_encode`、`hex_decode`。`pbkdf2_sha256(password, salt, iterations)` 使用 PBKDF2-HMAC-SHA-256，输出小写十六进制；`iterations` 必须 ≥ 1。

- 依据：`builtins.rs` `"crypto.*"`；`sha2` / `hmac` / `base64` / `hex` crate
- 约束：摘要与 HMAC 输出小写十六进制；Base64 使用标准字母表与填充。
- 约束：`base64_decode` / `hex_decode` 输出 UTF-8 字符串；非法 UTF-8 使用替换字符，非法编码 MUST 报错。
- 约束：不得把 `hmac_sha256` 实现成普通拼接哈希；必须使用 HMAC 构造。

#### Scenario: R2-crypto 场景

- **Given** `Crypto.Sha256("abc")`，**When** 运行，**Then** 返回 `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad`。
- **Given** `Crypto.Base64Decode("d2FuZw==")`，**When** 运行，**Then** 返回 `wang`。
- **Given** `Crypto.HmacSha256("key", "data")`，**When** 运行，**Then** 返回与标准 HMAC-SHA-256 一致的 64 位十六进制串。
- **Given** `Crypto.Pbkdf2Sha256("password", "salt", 1)`，**When** 运行，**Then** 返回 `120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b`。

### Requirement: R3-compress — gzip / zlib Base64 往返 [implemented]

`compress` MUST 提供 `gzip_base64`、`gunzip_base64`、`zlib_base64`、`unzlib_base64`，压缩结果以标准 Base64 字符串承载。

- 依据：`builtins.rs` `"compress.*"`；`flate2`
- 约束：`gunzip_base64` / `unzlib_base64` MUST 能在同一实现内还原原文；损坏输入 MUST 报错。
- 约束：二进制结果不得直接塞进 `string`；必须 Base64，避免 UTF-8 损失。

#### Scenario: R3-compress 场景

- **Given** `let p = Compress.GzipBase64("hello wang");`，**When** `Compress.GunzipBase64(p)`，**Then** 返回 `hello wang`。
- **Given** 损坏的 Base64 / gzip 数据，**When** 解压，**Then** 返回非零错误诊断，不 panic。

### Requirement: R4-http — HTTP/HTTPS 客户端与最小服务端 [implemented]（native + AOT http:// client/server）

`Http.Get(url)` 与 `Http.Post(url, body)` MUST 返回 JSON 对象 `{status: i64, headers: object, body: string}`；非 2xx MUST 仍返回响应对象，不抛异常。

#### Scenario: R4-http 场景

- **Given** 本地 `python -m http.server` 提供 `hello.txt`，**When** `Http.Get("http://127.0.0.1:18080/hello.txt")`，**Then** `status=200` 且 `body=hello-http`。
- **Given** `https://example.com/`，**When** `Http.Get`，**Then** `status=200` 且 body 非空。
- **Given** `Http.Post("https://postman-echo.com/post", "wang")`，**When** 运行，**Then** `status=200`。
- **Given** `fn hello(req: string) -> string { return "hello http"; }` 与 `Http.Serve(18081, "hello")`，**When** 解释器或 AOT 编译产物运行并请求 `http://127.0.0.1:18081/`，**Then** 返回 200 且 body 为 `hello http`。
- **Given** `Http.Method("GET /players/7?mode=full HTTP/1.1\r\nHost: wang\r\n\r\n")`，**When** 运行，**Then** 返回 `GET`；`Http.Path` 返回 `/players/7`，`Http.Query` 返回 `mode=full`，`Http.Header(..., "host")` 返回 `wang`。

**R4-http 约束与验证依据**

`Http.Serve(port, handler)` MUST 阻塞监听 `0.0.0.0:port`，每个请求把原始请求文本传给命名 handler，并把 handler 返回值写回；handler 返回非 `HTTP/` 开头的内容时 MUST 包装为 200 文本响应。

- 依据：`builtins.rs` `"Http.Get" | "Http.Post" | "Http.Serve"`；`ureq`（rustls）与 `std::net::TcpListener`
- 约束：只允许 http/https；其他 scheme MUST 报错。
- 约束：TLS 必须校验证书链；不得关闭校验。
- 约束：`Http.Serve` 只提供单连接串行处理；提供 `Http.Method/path/query/header/response` 基础路由 helper，不提供路由表/HTTP2/streaming/超时参数。
- 约束：Wasm 对 `http.*` MUST 显式报错；AOT 支持 `http://` 的 `Http.Get`/`Http.Post`，以及端口为整数字面量、handler 同程序声明的 `Http.Serve`；`https://` MUST 在代码生成阶段显式报错，错误文本含 `not available in the AOT backend yet`。

### Requirement: R5-boundary — 平台可用面 [implemented]

- native 解释器：四个命名空间全部可用。
- wasm：`uuid` / `crypto` / `compress` 可用；`http` MUST 报 `http is not available in the WebAssembly runtime`。
- wang2cpp AOT：`uuid` / `crypto` / `compress` MUST 可用（内置 C++ 实现；compress 为 gzip/zlib stored DEFLATE 往返）；`Http.Get`/`Http.Post` MUST 支持 `http://`（内置 socket）；`Http.Serve` MUST 支持字面量端口 + 同程序 handler 的阻塞 HTTP/1.1 服务端；`https://` MUST 在代码生成阶段显式拒绝，错误文本含 `not available in the AOT backend yet`；不得生成运行时才失败的二进制。

#### Scenario: R5-boundary 场景

- **Given** `wang build --target native examples/stdlib_ext.wang`，**When** 编译，**Then** 退出码 0，AOT 产物输出 `stdlib ext ok`。
- **Given** 一个调用 `Http.Get("http://127.0.0.1:18082/hello.txt")` 的程序，**When** AOT 编译并运行本地回环服务，**Then** `status=200` 且 `body=hello-http`。
- **Given** 一个调用 `Http.Serve(8080, "hello")` 的程序，**When** AOT 编译并运行，**Then** `http://127.0.0.1:8080/` 返回 200 且 body 为 handler 结果。
- **Given** 一个调用 `Http.Get("https://example.com/")` 的程序，**When** AOT 编译，**Then** 退出码非 0，stderr 含 `not available in the AOT backend yet`。
- **Given** 一个只调用 `Crypto.Sha256("abc")` 与 `Uuid.New()` 的程序，**When** AOT 编译并运行，**Then** SHA-256 为 `ba7816bf...15ad`，UUID 匹配 36 字符 v4 格式。
- **Given** wasm bundle 调用 `Http.Get`，**When** 运行，**Then** 返回 WebAssembly 不可用错误。

**R5-boundary 约束与验证依据**

- 依据：`builtins.rs` 的 `cfg(target_arch = "wasm32")`；`codegen.rs` 的 builtin 前缀检查；`wang2cpp_runtime.hpp` 的 UUID / crypto / compress 实现
- 约束：平台不支持时 MUST 显式错误，不能静默返回空值。
