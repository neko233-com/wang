## ADDED Requirements

### Requirement: R14-virtual-path — 与宿主无关的相对资源键

纯 Wang 的 `fs.virtual_path(path)` 和 `fs.resolve_virtual(base, child)` MUST 返回 `VirtualPath { ok, code, value }`。成功时 code 为空，失败时 value 为空，不访问宿主、查询环境、授予权限或改变现有 Sys 文件接口。

从左向右按斜杠或反斜杠拆段；跳过内部空段和点段，双点只退一层，越过参数自身的根当场报 `parent_escape`。先检查每一段，再允许后面的双点消去它。根键为 `.`，其它段以单个斜杠连接，保留大小写和 Unicode 原文，不解码百分号。
先校验基目录再独立校验子键。子键 MUST 不能回退到基目录之上；根键作为拼接单位元；拼接后再检查总字节上限。上述约束只适用于逻辑资源键，不代表真实路径的隔离、权限、长度或文件名合法性。

#### Scenario: 归一与基目录边界
- **WHEN** 基目录为 `pack//.`，子键为 `old/../茶.png`、`.` 或 `../茶.png`
- **THEN** 分别返回 `pack/茶.png`、`pack` 或不含部分结果的 `parent_escape`，前两个键再次归一不变。

### Requirement: R15-virtual-name — 资源段的保留名与非法字符

`fs.virtual_path` 和 `fs.resolve_virtual` 遇到普通段中的 ASCII C0、DEL、冒号、双引号、星号、小于号、大于号、问号、竖线，或结尾的 ASCII 空格和点，MUST 报 `invalid_name`。首个点之前的部分移除尾随 ASCII 空格后，按 ASCII 忽略大小写拒绝 CON、PRN、AUX、NUL、CONIN$、CONOUT$ 和 COM/LPT 后接单个 1–9 或 ¹²³ 之一（`reserved_name`）。

#### Scenario: 拒绝宿主特有拼写
- **WHEN** 输入有盘符、UNC、NUL 字节、`aux.txt/../a` 或 `LPT²`
- **THEN** 得到对应的根或名称错误，后续回退不能抹去先前的错误。

### Requirement: R16-virtual-budget — 输入与输出限额

`fs.virtual_path` 和 `fs.resolve_virtual` 的每个原始参数及最终规范键MUST 各限 4096 个 UTF-8 字节。单个参数按顺序拒绝空串（`empty_path`）、超限（`path_too_long`）以及以任一种分隔符开头的路径（`rooted_path`）。

#### Scenario: 字节预算独立计算
- **WHEN** 单项或规范化合并后的键正好为 4096 个 UTF-8 字节，再多一个字节
- **THEN** 边界值成功，超出后报告 `path_too_long`，不截断多字节字符。
