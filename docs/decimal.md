# decimal — 精确十进制

**已写待验**。[decimal.wang](../crates/wang-core/stdlib/decimal.wang) 用 Wang 编写，以 [bigint](bigint.md) 的整数算法计算，不引入浮点运算或新的 Rust 数值库。目标用途包括金额、精确计量和按规则取整。

```wang
import decimal;

fn main() {
    let subtotal = decimal.mul("19.99", "3");
    Io.Println(decimal.round(subtotal, 2, "exact"));
    Io.Println(decimal.divide(subtotal, "2", 2, "half_even"));
}
```

期望分别得到 `59.97`、`29.98`。两者都是十进制字符串；请直接传入原始文本。若输入已经经过 float64，转换成字符串无法恢复丢失的位数。

## 接口

- 输入格式：可选的一个 `+` 或 `-`，随后是至少一个 ASCII 数字，可选小数点及至少一个小数位。拒绝空白、指数、下划线、`.5`、`5.` 等输入。用 `is_valid(s)` 在进入运算前检查。
- `normalize(s)`、`neg(s)`、`abs(s)` 返回规范文本。去掉正号、整数前导零和无意义的小数尾零；没有负零。`sign(s)` 和 `compare(a,b)` 返回 -1、0 或 1。
- `add(a,b)`、`sub(a,b)`、`mul(a,b)`、`rem(a,b)` 返回精确的规范结果。余数按向零截断的商计算，与被除数同号或为零。`pow(s, exponent: int32)` 的指数必须非负，零次幂为 1。
- `round(s, places: int32, mode: string)` 定标，`divide(a,b,places: int32,mode: string)` 定标除法。结果恰好保留 places 位小数，包括尾零；places 为 0 时不输出小数点。先对齐整数系数，再按完整商余一次舍入，不做中间近似。

| mode | 规则 | -2.5 取整数 | 2.5 取整数 |
|---|---|---|---|
| `toward_zero` | 向零 | -2 | 2 |
| `away_zero` | 远离零 | -3 | 3 |
| `floor` | 向负无穷 | -3 | 2 |
| `ceiling` | 向正无穷 | -2 | 3 |
| `half_up` | 最近，中点远离零 | -3 | 3 |
| `half_down` | 最近，中点向零 | -2 | 2 |
| `half_even` | 最近，中点取偶 | -2 | 2 |
| `exact` | 不允许舍弃非零位 | 报错 | 报错 |

**边界**：输入小数位、目标位、乘法的原始位数之和、幂的原始位数乘指数均不得超过 1,000,000，按去除尾零前计算。非法输入、位数越界、负指数、除零、未知模式和 exact 不精确都会 Panic。该上限不是性能承诺；调用方必须结合内存和执行预算限制位数与指数。

## 依赖与门禁

不需要外部依赖声明。受限 profile 须同时允许 `decimal`、`bigint` 和两包使用的原语。只有 bigint 的工程不应引入 decimal；同时导入两包时 bigint 在模块图与归档中应只有一份。无文件、网络或时钟依赖。

集中验收依据：[小数用例](../crates/wang-core/stdlib/tests/decimal.test.wang)、[真实传递依赖、错误路径、归档重载](../crates/wang-core/tests/stdlib_policy.rs)、[综合入口](../examples/tests.test.wang)。解释器、native、wang2cpp、归档及各系统分别记录结果。
