## Why
现存四个独立库使用旧内置调用与测试名，实际无法在当前 CLI 通过门禁，Redis 还混用了字符和字节长度。
## What Changes
迁移本机独立库，修正缓存存在性与 RESP2 帧解析，严格区分缺失仓库和实测。
## Capabilities
### New Capabilities
- external-libraries: 独立库兼容、互通与验收。
## Impact
独立库各自维护；主仓仅覆盖门禁、规范与文档。
