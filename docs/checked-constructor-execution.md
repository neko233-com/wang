# 共用构造初始化计划

类和值结构的显式构造都按**字段声明顺序**对初始化表达式各求值一次，和字面量中书写位置无关。若要控制其他求值顺序，先在构造前计算局部变量。例如：

```wang
class Pair {
    first: int;
    second: int;
}

let pair = new Pair { second: compute_second(), first: compute_first() };
```

这段先调用 `compute_first`，再调用 `compute_second`。之前 Cranelift 的类构造可能反过来执行，现在与解释器和值结构一致。字段定义、引用语义、值复制和 ABI 不变。反射和默认构造不执行显式初始化表达式，不在这个变更范围内。
