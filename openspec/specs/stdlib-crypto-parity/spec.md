# stdlib-crypto-parity — 对标 Go `crypto/*` 的加密库

## Purpose

> 范围：`crypto.*` 命名空间的算法覆盖、API 形状、平台实现与验收向量。
> 不含：TLS 握手（`stdlib-network` 的 `https`/`wss` TLS 边界）、口令哈希的存储策略（应用层）。
> 实现：`crates/wang-core/src/builtins.rs`（解释器）、`crates/wang-aot/src/runtime_types.c`（AOT 切片）、`docs/stdlib.md`。
> 基线：2026-12-09，仅 SHA-1/SHA-256/SHA-512/HMAC/PBKDF2/Base64/Hex 已实现。

## Requirements

### Requirement: stdlib-crypto-parity 约束

密码库 MUST 按下列接口和测试向量逐项验证与 Go 的互操作性。

#### Scenario: GCM 密文被改动一位

- **WHEN** GCM 密文被改动一位
- **THEN** 认证失败并且不返回明文。

**stdlib-crypto-parity 约束与验证依据**

**总览**

| 需求 | 主题 | 状态 |
|---|---|---|
| C1-api-shape | API 与 Go `crypto/*` 一一对应 | [planned] |
| C2-hash | SHA-1/256/512、MD5（仅兼容） | [partial] Cranelift 支持 SHA-1/256；不得推断 SHA-512 和 MD5 可用 |
| C3-mac-kdf | HMAC-SHA256、PBKDF2-SHA256（hex 语义与解释器一致） | [implemented] |
| C4-aead | AES-256-GCM、ChaCha20-Poly1305 | [planned]（P0 / P2） |
| C5-random | CSPRNG `crypto.random_bytes(n)` | [planned]（P0） |
| C6-asymmetric | Ed25519、ECDSA P-256、RSA（PKCS#1 v1.5 / PSS） | [planned] |
| C7-x509 | 证书 DER 解析与链校验 | [planned]（P2） |
| C8-subtle | 恒定时间比较 `crypto.constant_time_eq` | [planned]（P0） |
| C9-no-thirdparty | 不引入 OpenSSL/mbedTLS 等外部运行时 | [planned] |
| C10-vectors | Go 生成的 NIST/RFC 向量；解释器与 Cranelift 逐字节比较，Wasm 单列 | [planned] |

**约束**

- **C1** MUST 保持 Go 命名与参数顺序：`aes_gcm_seal(key, nonce, plaintext, aad) -> byte[]`，`open` 返回 `Result` 语义信封（`{ok, kind, message, value}`），认证失败 MUST 返回 `kind = "auth"`，不得返回明文或部分明文。
- **C5** MUST 使用系统 CSPRNG（Windows `BCryptGenRandom`、Linux `getrandom`、macOS `SecRandomCopyBytes`、WASM `crypto.getRandomValues`）；禁止时间种子 PRNG。
- **C8** MUST 恒定时间，禁止 `==` 短路比较密钥/MAC。
- **C9** MUST 在 freestanding AOT 切片可编译（无 libc、无外部符号），内存经内部 `t_alloc`。
- **C10** 每算法至少 3 组向量（正常、边界长度 0/1/块边界、已知错误用例），解释器与 AOT 跑同一 JSON 向量文件。
- **错误面**：密钥长度非法 MUST 在调用时返回 `{ok:false, kind:"key"}`，不得 panic 或静默截断。

**场景**

1. 给定 Go `crypto/aes` GCM 标准向量，`crypto.aes_gcm_seal` 输出 MUST 与 Go 逐字节一致。
2. 篡改密文 1 bit，`crypto.aes_gcm_open` MUST 返回 `ok=false, kind="auth"`。
3. `--trim=aggressive` 未引用 crypto 时，产物 MUST 不含 AES/SHA 常量表符号。

### Requirement: C11-hash-boundary — 尾块填充
native SHA-1 和 SHA-256 MUST 保留长度模 64 为 56 至 63 的最后一块中的有效数据和填充起始位。

#### Scenario: 两个填充块
- **WHEN** 测试 55、56、63、64、119、120、127、128 字节消息
- **THEN** 两种摘要同独立参考实现逐字节相同。
