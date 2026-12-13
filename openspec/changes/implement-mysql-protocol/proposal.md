## Why
本机 MySQL 独立仓库只有 SQL 构建器。数据库和其他网络库需要一致的字节缓冲、大小端整数及可测的分帧。
## What Changes
通用二进制工具进入内置包；协议、认证、查询与参数绑定留在独立仓库。
## Capabilities
### Modified Capabilities
- external-libraries: MySQL 客户端和实服门禁。
- stdlib-bytes: binary 包、十六进制与 C++ 字节路径。
- selfhost-subset: 宿主与子集编译器统一缓冲类型名。
- stdlib-fs: 回环测试暴露 C++ Sys.OsArgs 固定返回空数组，改为传递实际参数。
## Impact
标准库、类型检查、代码生成、独立 MySQL 仓库、测试与文档。
