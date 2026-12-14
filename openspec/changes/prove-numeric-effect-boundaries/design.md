## Decisions
使用当前 Compute 折叠值与 Integer 宽度，不另建求值器。对变量以及有符号 -1 保守拒绝。浮点有序比较可在 VM 产生 NaN 错误，所以不能签收 NoPanic。检查继续扫描实参和子表达式。
