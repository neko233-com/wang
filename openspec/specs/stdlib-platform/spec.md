# stdlib-platform — UUID、密码学、压缩与 HTTP 客户端

## Purpose

> 范围：`uuid` / `crypto` / `compress` / `http` 四个内置命名空间的签名、平台边界与验收。
> 实现：`crates/wang-core/src/builtins.rs`、`checker.rs`、`crates/wang-aot/src/lib.rs`、`runtime_types.c` 和 `compress_runtime.inc`；示例 `examples/stdlib_ext.wang`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-uuid | UUID v4 / v7 | [implemented]（解释器 / wasm）；Win64 自链接见 [定向用例](../../../crates/wang-cli/tests/uuid_windows.rs) |
| R2-crypto | SHA-256 / SHA-512 / HMAC / PBKDF2 / Base64 / Hex | [partial] 原生覆盖范围见 R5 和 [crypto parity](../stdlib-crypto-parity/spec.md) |
| R3-compress | gzip / zlib 的 Base64 往返 | [partial] 原生只支持 stored DEFLATE 子集 |
| R4-http | HTTP/HTTPS 客户端 + 阻塞 HTTP/1.1 服务端 | [partial] 解释器；原生网络请求与服务端未接入 |
| R5-boundary | 原生 / Wasm / 解释器可用面 | [partial] |

## Requirements

### Requirement: R1-uuid — UUID v4 / v7 [implemented]

`Uuid.New()` MUST 返回有随机位的 RFC 4122 v4 UUID；`Uuid.V7()` MUST 将 Unix 毫秒时间戳低 48 位按大端放在前六字节，并填入随机尾部。两者均输出 36 字符小写标准格式，版本分别为 4、7，变体最高两位为 `10`。源码 VM 与归档 VM 使用现有 VM 随机源。Win64 自链接程序每次调用 MUST 取得新的系统随机字节；系统接口不可用时必须报错而非回退到固定值。接口不保证唯一、严格单调或密码学安全。

#### Scenario: R1-uuid 场景

- **Given** `Io.Println(Uuid.New());`，**When** `wang run`，**Then** stdout 匹配 `[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}`。
- **Given** `Io.Println(Uuid.V7());`，**When** `wang run`，**Then** 第三段首字符为 `7`。

#### Scenario: Windows 三路标识符样本

- **WHEN** 同一合法程序分别用源码 VM、独立归档 VM 和 Win64 自链接 PE 连续生成 64 对 v4、v7
- **THEN** 逐个核对小写十六进制、连字符位置、版本、变体和 v7 毫秒时间窗；每路样本内检查 v4 与 v7 各自无重复且 v7 去掉时间后仍有变化，不要求三路字节相同或按生成顺序递增。

#### Scenario: Win64 系统随机源不可用

- **WHEN** Win64 的系统库加载、随机函数查找、取数或对应模块释放失败
- **THEN** 对每个成功加载的引用都先尝试释放一次，再以 `uuid: system random source unavailable` 失败，不交付空串、固定串或部分结果。

### Requirement: R2-crypto — 基础密码学原语 [partial]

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

### Requirement: R3-compress — gzip / zlib Base64 往返 [partial]

`compress` MUST 提供 `gzip_base64`、`gunzip_base64`、`zlib_base64`、`unzlib_base64`，压缩结果以标准 Base64 字符串承载。

- 依据：`builtins.rs` `"compress.*"`；`flate2`
- 约束：`gunzip_base64` / `unzlib_base64` MUST 能在同一实现内还原原文；损坏输入 MUST 报错。
- 约束：二进制结果不得直接塞进 `string`；必须 Base64，避免 UTF-8 损失。

#### Scenario: R3-compress 场景

- **Given** `let p = Compress.GzipBase64("hello wang");`，**When** `Compress.GunzipBase64(p)`，**Then** 返回 `hello wang`。
- **Given** 损坏的 Base64 / gzip 数据，**When** 解压，**Then** 返回非零错误诊断，不 panic。

### Requirement: R4-http — HTTP/HTTPS 客户端与最小服务端 [partial]（解释器）

`Http.Get(url)` 与 `Http.Post(url, body)` MUST 返回 JSON 对象 `{status: i64, headers: object, body: string}`；非 2xx MUST 仍返回响应对象，不抛异常。

#### Scenario: R4-http 场景

- **Given** 本地 `python -m http.server` 提供 `hello.txt`，**When** `Http.Get("http://127.0.0.1:18080/hello.txt")`，**Then** `status=200` 且 `body=hello-http`。
- **Given** `https://example.com/`，**When** `Http.Get`，**Then** `status=200` 且 body 非空。
- **Given** `Http.Post("https://postman-echo.com/post", "wang")`，**When** 运行，**Then** `status=200`。
- **Given** `fn hello(req: string) -> string { return "hello http"; }` 与 `Http.Serve(18081, "hello")`，**When** 解释器运行并请求 `http://127.0.0.1:18081/`，**Then** 返回 200 且 body 为 `hello http`。
- **Given** `Http.Method("GET /players/7?mode=full HTTP/1.1\r\nHost: wang\r\n\r\n")`，**When** 运行，**Then** 返回 `GET`；`Http.Path` 返回 `/players/7`，`Http.Query` 返回 `mode=full`，`Http.Header(..., "host")` 返回 `wang`。

**R4-http 约束与验证依据**

`Http.Serve(port, handler)` MUST 阻塞监听 `0.0.0.0:port`，每个请求把原始请求文本传给命名 handler，并把 handler 返回值写回；handler 返回非 `HTTP/` 开头的内容时 MUST 包装为 200 文本响应。

- 依据：`builtins.rs` `"Http.Get" | "Http.Post" | "Http.Serve"`；`ureq`（rustls）与 `std::net::TcpListener`
- 约束：只允许 http/https；其他 scheme MUST 报错。
- 约束：TLS 必须校验证书链；不得关闭校验。
- 约束：`Http.Serve` 只提供单连接串行处理；提供 `Http.Method/path/query/header/response` 基础路由 helper，不提供路由表/HTTP2/streaming/超时参数。
- 约束：Wasm 不提供 HTTP 网络请求。Cranelift 的 `Http.Response` 仅构造响应文本，不提供 `Http.Get`、`Http.Post` 或 `Http.Serve`；这些调用 MUST 在构建期显式失败。未来开放明文 HTTP 后仍须显式拒绝未实现的 TLS，不能用明文请求替代。

### Requirement: R4-response — exact in-memory response bytes

For ordinary status and media text, `Http.Response(status, media, body)` MUST emit the VM's HTTP/1.1 status line, Content-Type, Content-Length and Connection: close fields with CRLF, a blank CRLF, then the original body. The length MUST count UTF-8 bytes, including U+0000. No header literal terminators, trailing padding or other bytes may be inserted. This is text construction, not network I/O.

#### Scenario: Empty and ASCII responses

- **WHEN** the caller supplies a 204 empty body or the three router responses
- **THEN** the byte counts are respectively 0, 2, 14 and 9; the first body starts immediately after the last header separator and contains no bytes.

#### Scenario: Body containing multiple scalar widths and NUL

- **WHEN** the caller supplies `猫🙂` or `a\0b\r\n猫🙂` as Wang text
- **THEN** Content-Length is respectively 7 or 12, and the exact body bytes including the suffix after the NUL are retained.

### Requirement: R5-boundary — 平台可用面 [partial]

- native 解释器：四个命名空间全部可用。
- wasm：`uuid` / `crypto` / `compress` 可用；`http` MUST 报 `http is not available in the WebAssembly runtime`。
- Cranelift 原生 MUST 支持 `examples/stdlib_ext.wang` 中的 UUID、密码摘要和 gzip/zlib stored DEFLATE 往返。块长度、校验和或编码无效时必须报错；不支持固定或动态 Huffman 解码。HTTP 能力独立验收，不从 TCP 支持推断。 原生未接入 `Crypto.Sha512`，编码错误与非 UTF-8 文本的处理需单独对照。不得用 SHA-256 通过代替 SHA-512，或把标准库命名空间可解析当作全部 API 可用。

#### Scenario: R5-boundary 场景

- **Given** `wang build examples/stdlib_ext.wang --target native`，**When** 编译并执行原生产物，**Then** 退出码 0，首行核对 UUID 格式，末行输出 `stdlib ext ok`。
- **Given** 未实现的 HTTP 功能，**When** 原生编译，**Then** 明确拒绝，不生成伪成功的二进制。
- **Given** 一个调用 `Http.Serve(8080, "hello")` 的程序，**When** 原生服务端尚未接入时编译，**Then** 明确拒绝；后续接入时必须通过真实回环请求验证 200 响应和 handler 内容。
- **Given** `Http.Get("https://example.com/")`，**When** 当前原生编译，**Then** 退出码非 0，诊断指出 `Http.Get` 不受支持；未来只支持明文 HTTP 时，TLS 专项错误必须含 `not available in the AOT backend yet`。
- **Given** 一个只调用 `Crypto.Sha256("abc")` 与 `Uuid.New()` 的程序，**When** AOT 编译并运行，**Then** SHA-256 为 `ba7816bf...15ad`，UUID 匹配 36 字符 v4 格式。
- **Given** wasm bundle 调用 `Http.Get`，**When** 运行，**Then** 返回 WebAssembly 不可用错误。

**R5-boundary 约束与验证依据**

- 依据：`builtins.rs` 的 Wasm 分支、`crates/wang-aot/src/lib.rs` 的 `builtin_call`、`runtime_types.c`、`compress_runtime.inc`、`tests/native-compress.test.wang`。
- 约束：平台不支持时 MUST 显式错误，不能静默返回空值。

### Requirement: Text and byte decode boundaries

`Crypto.HexDecode` and `Crypto.HexDecodeBytes` MUST trim only leading and trailing Unicode White_Space, accept either ASCII hex case and reject an odd byte count or any invalid digit. Empty input including trimmed whitespace succeeds. `Crypto.Base64Decode` MUST keep its existing standard alphabet, canonical padding and zero trailing bits without trimming or fallback. Invalid encodings fail before returning a value.

#### Scenario: Complete invalid hex pair
- **WHEN** either hex API decodes `41zz42`
- **THEN** the call fails with its own `crypto.hex_decode:` or `crypto.hex_decode_bytes:` diagnostic, not an empty or partial result

#### Scenario: Standard Base64 spelling
- **WHEN** decoding `Zg==`, `Zg`, `Zh==`, `Zm9=`, `_w==` or a spelling with leading whitespace
- **THEN** only the first spelling succeeds, producing `f`; each other call fails with `crypto.base64_decode:`

### Requirement: Encoded bytes that are not text

For valid encodings, `Crypto.HexDecode` and `Crypto.Base64Decode` MUST decode the payload like Rust `String::from_utf8_lossy`, preserving valid UTF-8 including NUL and BOM. `Crypto.HexDecodeBytes` MUST return the exact original bytes. This does not change strict `AsString`, raw compression buffers or explicit binary codecs.

#### Scenario: Split invalid prefix and valid remainder
- **WHEN** decoding `f09f4142` or `8J9BQg==` as text
- **THEN** the text consists of one U+FFFD followed by AB, whereas byte decoding the hex produces all four input bytes

#### Scenario: Empty or valid text
- **WHEN** decoding empty text or an encoding of EF BB BF 00
- **THEN** the respective results are the empty string and U+FEFF followed by U+0000, not a missing value or a trimmed string
