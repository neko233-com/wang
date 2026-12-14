## Decisions

- 上下文语法 `Option<bool>`；`Option.Some(value)` 和 `Option.None()` 编译成专用已经检查的构造调用。不需 import；已有词法绑定和模块别名仍优先。
- `Option.None()` 与 `Option.Some(binding)` 在 match 模式内可判别，`_` 可忽略载荷；保持已有 enum 的 `Option.None` 模式原义。值先匹配再读取载荷，载荷绑定仅在该臂守卫和结果内可见，不允许遮盖已有局部或参数，防止当前显式 take/var 分析把两个名字相同的绑定误认为同一个。
- 同一稳定内部编码：位 1 是存在位，位 0 是布尔载荷位；None=0，Some(false)=2，Some(true)=3。VM 内联 u8；原生内部 Wang 函数 ABI 用一既有 I64 传参/返回。不承诺该编码为持久化数据布局、C ABI 或堆密度。
- 首阶段不容许擦除、全局、字段、集合、泛型形参、异步、任务及 FFI 签名。没有从非布尔值/其他 Optional 形状恢复的动态通道。原生 Option 签名为对象内符号；C 嵌入对 Option 签名在执行函数前返回 UnsupportedValue，不添加 ABI 版本或新标签。
