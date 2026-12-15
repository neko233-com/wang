## ADDED Requirements

### Requirement: R4a-string-units — 不可变 UTF-8 与标量位置

Wang `string` MUST 表示不可变的合法 UTF-8。改变变量绑定、追加文本或修改可写字节缓冲，不得改写已发布的字符串。下标读写不能隐式选择字符串的索引单位。相等性和有序比较 MUST 使用原文，按无符号 UTF-8 字节的字典序，公共前缀相同则较短者在前，不在 NUL 处停止，不做大小写折叠或 Unicode 归一化。

#### Scenario: 组合附标和连接符没有隐藏的合并

- **WHEN** 读取 `"e\u{301}\0👩\u{200d}💻x"` 的长度、匹配位置或空分隔符拆分结果
- **THEN** `Len()` 为 7，`AsBytes().Len()` 为 16，`IndexOf("💻")` 为 5，`IndexOf("é")` 为 −1，拆分得到七个元素，其中 NUL 与 U+200D 各占一个标量
- **AND** `Substr(4, 1)` 只返回 U+200D；这些位置不是 UTF-16 码元或字素簇序号

#### Scenario: 显式复制与共享的边界

- **WHEN** 将字符串分别用 `AsBytes()`、`Bytes.FromString` 转换，取半开字节区间的 `Slice` 和 `View().Sub`，先从缓冲和视图取得 `AsString()` 再改写视图
- **THEN** 原缓冲可见改写，但原文、两份字符串快照、另一次转换和拷贝切片不变；`var` 允许重新绑定字符串但不允许用 `s[i]` 读取或写入

#### Scenario: 起点、长度和不完整字节窗口

- **WHEN** 对标量长度为 n 的字符串调用 `Substr(start, len)`
- **THEN** `0 <= start <= n` 且 `len >= 0` 时最多取剩余标量，起点为 n 时返回空串；负参数或起点大于 n 必须报错
- **AND** 字节切片和视图使用半开字节边界，不得倒置或越界；非法 UTF-8 调用 `AsString()` MUST 依 stdlib-bytes 报相对窗口的首个坏序列起始字节，不得借用窗外字节、返回前缀或替换字符
