# stdlib-csvstream — 分块读写分隔文本

## Purpose

为 Wang 业务库提供独立的分块读取、单行和整表写出能力，规定跨块引号、字段分隔、记录边界和资源限额的处理方式。状态：已写待验。不是文件流或外部对象映射库。

## Requirements

### Requirement: CSV1 — 分块文本和字段边界
内置包 `csvstream` MUST 以纯 Wang 实现，按 Unicode 标量接收已解码文本，跨块保留引号和换行状态。只跳过流首一个 BOM。引号仅在字段开头生效，双引号转义；引号外 CR、LF 或 CRLF 结束记录，引号内逐字保留。分隔符为一个非引号、非换行、非 BOM 标量。空输入无记录，空行有一个空字段，末尾分隔符保留空字段。

#### Scenario: 任意分块
- **WHEN** 在相邻引号之间、CRLF 中间和字段边界切分同一文本，任意插入空块，再结束输入
- **THEN** 每条完整记录只交付一次，字段、顺序与一次解析一致，前一批结果不被后续调用更改。

### Requirement: CSV2 — 上限和失败
解析器 MUST 限制每条记录的输入标量数（含语法字符和引号内换行，不含流首 BOM 与外层记录终止符）、列数及流的总记录数。非法配置明确失败。语法或超限错误返回稳定错误码与从一开始的逻辑记录和字段号，不回显内容。分块接口仍交付出错前已完整记录，解析失败（包括结束时发现截断）后不再消费输入并保留首个错误；整段接口失败不得返回部分记录。成功的 `finish()` 至多交付一次末行，后续 `finish()` MUST 返回成功空批。成功关闭后的 `feed`（包括空块）仅对本次调用返回 `finished`，不得消费输入、交付记录或改变已成功关闭的状态。

#### Scenario: 截断与过限
- **WHEN** 已完成一条记录，下一条跨块丢失闭引号或超过限制
- **THEN** 分块接口累计只交付首条；整段解析无记录；两种方式在同一位置报告同一错误。

#### Scenario: 结束成功后拒绝后续输入
- **WHEN** `finish()` 成功交付不带行尾的末行，或成功结束空流，随后再次喂入非空块或空块
- **THEN** `feed` 返回 `finished`、下条逻辑记录的位置和空行列表；再次 `finish()` 仍返回成功空批，已交付行保持不变。

### Requirement: CSV3 — 行编码与依赖
行编码 MUST 接受非空的只读字符串序列，逐列加引号、成对转义引号并写 CRLF，不做类型转换。`encode_rows(rows, delimiter)` MUST 接受只读的 `Row` 序列，使用相同的分隔符规则，并按顺序返回各行编码（含 CRLF）的拼接。空行序列输出空字符串；零字段行仍明确失败，一个空字符串字段仍是一条记录。不修改输入行及其字段，不增设解析上限。单独使用本包不引入文件、网络、JSON 或外部 wang-csv 包。

#### Scenario: 原样往返
- **WHEN** 字段含前导零、分隔符、BOM、双引号和多行文本
- **THEN** 在限额内以相同分隔符读回得到原字段；包别名不能绕过导入禁令，归档不包含无关包。

#### Scenario: 整表与逐行编码一致
- **WHEN** 已解析的不等宽行中含引号、换行、Unicode 和末尾空字段，将它们交给 `encode_rows`
- **THEN** 输出逐字节等于按原顺序拼接 `encode_row`，原行和字段保持不变，并能在原限额内读回。

#### Scenario: 空表与空字段不同
- **WHEN** 输入为空行序列或仅含一个空字符串字段的一行，并使用有效分隔符
- **THEN** 前者无输出，后者输出一对双引号与 CRLF；非法分隔符或零字段行明确失败。

### Requirement: CSV4 — 订单报表
订单样例 MUST 可以显式选择 CSV，默认保持 YAML。固定表头、非空数据、单币种和每行五列必须在输出前检查；两种输入共用金额、订单去重、过滤及汇总规则。

#### Scenario: 同一账本
- **WHEN** 分别导入等价的 YAML 与 CSV，或在被筛掉的 CSV 记录中引入重复编号或其他币种
- **THEN** 有效输入生成相同 JSON；错误返回非零且不创建报表。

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

### Requirement: Quote-free one-shot CSV ownership and error order

Quote-free one-shot CSV parsing MUST retain the same fields, scalar limits, first failure code and location as the streaming grammar and MUST NOT expose a partial batch or require Bytes. Leading BOM and CR/LF/CRLF behavior are unchanged. The one-shot path may materialize complete fields directly without changing public streaming Reader state or exposing a borrowed view.

#### Scenario: Canonical record width before a later extra column

- **WHEN** an unquoted row would exceed its scalar budget at the same delimiter that opens a disallowed column
- **THEN** the one-shot parser reports record_too_long at the existing field and returns no rows

#### Scenario: Unquoted Unicode with Bytes denied

- **WHEN** Bytes is denied and an unquoted row has a supplementary scalar, a combining mark or embedded NUL
- **THEN** the returned immutable field strings retain their contents and their limits use Unicode scalars, not UTF-8 bytes
