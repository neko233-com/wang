## ADDED Requirements

### Requirement: CSV5 — 可重试的单块输入限额

`Reader.feed_limited(chunk, max_chunk_chars)` MUST 在拆分字符串前核对本块的原始 Unicode 标量总数，包括 BOM、引号和所有换行。未终止时，负预算报 `invalid_chunk_limit`，超限报 `chunk_too_long`；两者返回本次调用前的记录和列号、零行，且不移动读取器，可重新分块重试。已失败或成功结束的流优先报告原错误或 `finished`。通过预算后，行为与 `feed` 一致。

#### Scenario: CRLF 与转义引号中间重试
- **WHEN** 上一块末尾是 CR 或引号内的第一个双引号，下一块超限被拒绝，随后以足够预算重试
- **THEN** 相邻 LF 不产生额外空行，成对双引号还原为一个引号，只交付一次完整记录

#### Scenario: 整块拒绝与解析失败不同
- **WHEN** 含完整首行和超列次行的块先被限额拒绝，再以恰好足够的预算送入
- **THEN** 首次无交付；重试交付首行并报告次行超列，此后再用负预算输入也只报告已发生的超列错误

### Requirement: CSV6 — 有限额的整行编码

`encode_row_limited(fields, delimiter, max_chars)` MUST 按完整编码后的 Unicode 标量数预检预算，包括成对转义、分隔符和末尾 CRLF。预算不足或为负时返回空字符串，不返回部分行；预算恰足或更大时与 `encode_row` 的结果相同。零字段或非法分隔符的错误策略不变，不能修改输入字段。

#### Scenario: 空字段及引号的精确预算
- **WHEN** 对单个空字段或仅有一个双引号的字段分别使用 4 或 6 的预算
- **THEN** 均可编码完整记录；各少一个标量都返回空字符串
