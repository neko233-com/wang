## Decisions

- 复用 checked inline-sum descriptor。数据低位永远是载荷原始位，载荷最高位之上的一位为判别位。Option 保留位 1 和编码 0/2/3；Result 低 32 位承载完整有符号 int32 的原始位，位 32 以 0 表示 Ok、1 表示 Err。
- Result VM 内联 u64，原生用既有 I64 内部槽。读取载荷只在已匹配的臂中执行：截取低 32 位并符号扩展。没有 payload sentinel、指针、JSON 或 C 运行时函数。
- 无守卫的 Ok/Err 两种模式覆盖全部；有守卫不算覆盖；拒绝遮蔽现有局部或参数。构造式的载荷仅按源码求值一次。
- 同 Optional 的显式局部初始化、普通 Wang 函数调用和边界拒绝规则。不改变同名类型、导入别名、枚举的无括号模式。C embedding 继续以现有错误码在运行前拒绝任何 inline-sum 签名。
