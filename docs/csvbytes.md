# csvbytes：从分块 UTF-8 导入 CSV

仅需要组装 UTF-8 字节窗口时使用 `import csvbytes;`。此包组合已存在的 [UTF-8 解码器](utf8.md) 和 [CSV 阅读器](csvstream.md)。不读取文件，不拥有输入，调用者可以重用每次传入的缓冲区。旧包不自动导入本包。

- `reader(delimiter, max_columns, max_chars, max_records)` 使用原 CSV 参数和规则。编号、字段和空值保持字符串，表头、类型、主键去重和提交策略由业务决定。
- `feed_window(data, offset, length, max_chunk_bytes) -> Chunk` 读取这一次的半开字节窗口。offset 是在当前缓冲区内的位置，后续块可来自不同缓冲区；它们的有效字节必须按输入顺序连续提交。单块超限或窗口非法时，两个读取器不前进，可修正参数后提交同一片数据。每次最多暂存一个尚未完整的 UTF-8 字符，成功返回的这批文本和行受单块与记录预算约束；不复制或拼接整份输入。调用期间请勿从其他任务更改这段数据。
- `finish()` 先完成 UTF-8，再完成 CSV，成功时可交付最后一个没有换行的 CSV 记录。成功结束后重复 finish 返回空批；再 feed 返回 `finished`。
- 总是先看外层 `chunk.ok`。成功时 `chunk.batch.rows` 是本次新交付的行；即使没有行，也可能已保存半个字符或半条记录。

| stage | 含义 |
|---|---|
| 空字符串 | 成功，`byte_at=-1`。 |
| `input` | 原解码器输入窗口或限额错误，`byte_at=-1`，不产生行。 |
| `utf8` | 坏 UTF-8 或流尾截断；`byte_at` 是从全流 0 开始的字节位置，不含每个缓冲区的前缀。该次没有任何文本交给 CSV；错误保持。 |
| `csv` | 原 CSV 错误，`byte_at=-1`，用 `batch.record` 和 `batch.column`。原读取器在这批中已完整交付的行仍在批中，只交付一次；以后不再接受或解码输入。 |
| `lifecycle` | 成功结束后继续 feed，`code="finished"`。 |

一次调用先验整个该字节窗口的 UTF-8，再把成功结果交给 CSV。所以同一块里，UTF-8 错误优先于潜在的 CSV 错误，不保证混合错误按字节出现顺序报告。已经交付给调用者的旧批次不会回滚；需要整文件原子提交时由业务保存或延迟应用行。`batch.ok` 仅报告 CSV 自己的状态，不能替代外层 `chunk.ok`。

[本地目录导入测试](../tests/fixtures/csvbytes-catalog-import.wang)拆开 BOM、多字节字符、CRLF 和转义双引号，再将带前导零的编号与本地化文本写入有序目录。
