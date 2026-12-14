## Context

同一字节缓冲跨列共享；原始 memview 只认识字节下标。已有 Int32Table.contains_rows 验证类型形状、缓冲区长度、起点和行数。源码 `bytes`、`memview` 没有扩容接口；解释器视图持有底层 bytes 的强引用。

## Decision

用 `column_window(column, start, count)` 复用 existing shape/range validation，在验证成功后再计算 `start_byte` 和 `end_byte`。两字段都是 int32；依靠现有值布局，不创建数据对象。跨列、溢出参数、伪造表及负值统一报 `soa: invalid column window`。末尾零长度窗口合法。若原生测试失败处理器返回，返回偏移 -1/-1，不把失败伪装成合法空窗。

调用者在同一张表的 `data.View().Sub(start_byte, end_byte)` 上使用结果。既有运行时头部保存相同负载的地址/窗口，不复制字节。描述值本身没有所有者字段；不增加静态借用、重分配失效、独占写或跨线程传递保证。标准库没有增加返回借用的入口。

## Trade-off

由调用者把同表数据与窗口组合，保留了现有运行时和 opt-in ownership 约束。描述值不应在别的布局或表上用于寻址；类型系统不强制。
