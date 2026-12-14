## Why

现有 CSV 读取直接返回行列表，而写出需要每个调用方重新编写行遍历与拼接。需要一个业务数据可直接使用的整表写出函数，保留已有转义和逐行契约。

## What Changes

在已有纯 Wang `csvstream` 包追加 `encode_rows(ReadOnlyList<Row>, delimiter)`。整表输出等于逐行编码再连接，保持顺序、原始数据及行尾。不改读取器、现有单行 API、包权限、CLI 或原生运行时。

## Impact

受影响范围：`stdlib-csvstream` 的 CSV3、Wang 源码及用例、`docs/csvstream.md`。
