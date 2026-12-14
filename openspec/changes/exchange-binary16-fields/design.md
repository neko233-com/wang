## Context

采用 [binary16 存储格式](https://docs.python.org/3/library/struct.html#format-characters) 和 [binary32 到 binary16 最近偶数舍入](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/lang/Float.html#floatToFloat16(float))。Wang 数值 NaN 与现有 Math 位转换一样规范化，不能用于保存载荷。

## Goals / Non-Goals

在旧 binary_float 中使用 binary 的完整窗口检查、Math 的 binary32 位接口，复用 VM 和原生路径。不承诺任意实数直接到 binary16 的一次舍入；输入已是 float32。不新增语言类型或 FFI。

## Decisions

- 读取从两字节整数分离符号、五位指数和十位尾数。正常指数偏置增加 112。非零次正规尾数左移至隐含位，最多十次，精确扩展为 binary32。
- 写入从 float32 位型分离字段。正规范围的 binary32 有偏指数 113–142 将尾数按 8192 为单位取最近偶数，结果 1024 自然向指数进位。指数 102–112 则计入隐含位，按 2⁻²⁴ 为单位做一次舍入，至多再把除数翻倍十一次，保留所有舍入所需的位。更小的值带符号归零；更大的值除 NaN 外带符号溢出为无穷。
- 中间值为非负 int64；单字段常数空间和常数上界，不构造数组或字符串。依赖已有整数读写和 put 校验，保留两种错误处理约定。

## Risks / Trade-offs

单纯编解码互测无法发现互相抵消的错误。独立检查全部 65536 读出值、回写字节及选取的舍入区间邻点，专测非对齐、哨兵、短字段和重试。工作范围为 Foshan Windows x64 局部组；未验其他平台。本批为增加入口，回退时先移除示例和新调用者，再还原本变更。
