# stdlib-decimal — 精确十进制数

## Purpose
定义精确小数的格式、定标、除法与内置包依赖边界。使用任意精度整数系数处理金额计算，明确舍入方式、尾零保留规则以及无效输入的错误行为。

## Requirements

### Requirement: R1-exact-decimal — 精确十进制值
decimal MUST 用纯 Wang 源码导入 bigint，以有符号整数系数和小数位数表示十进制串，不依赖浮点转换。输入为可选的正负号、至少一个 ASCII 数字和可选的小数点及小数位，点两边都必须有数字。常规输出无负零、正号、冗余前导零或小数尾零。比较、加减、乘法、余数、非负整数幂保持精确。

#### Scenario: 金额和超宽输入
- **WHEN** 计算 0.1 与 0.2 之和，或在超过 64 位的整数部分后保留小数
- **THEN** 得到精确结果，绝不先舍入至浮点精度。

### Requirement: R2-rounding — 定标和除法
round 与 divide MUST 要求调用方提供非负目标小数位和明确的舍入模式。结果保留指定尾零。支持向零、远离零、向下、向上、中点远离零、中点向零、中点取偶和仅接受精确结果。舍入应根据完整余数决定，不得二次舍入。非法格式、除零、未知模式、超出范围的位数或不精确的 exact 运算必须报错。

#### Scenario: 负值与中点
- **WHEN** 取两位小数，分别对 -1.225 和 -1.235 使用 half_even
- **THEN** 返回 -1.22 和 -1.24；不能使用 float64 近似判断。

### Requirement: R3-packaging — 真实包依赖
decimal MUST 通过标准 import 引用 bigint，不复制整数算法。启用模块策略时两包均需授权。归档中两包各一份；只用 bigint 不自动加入 decimal。

#### Scenario: 传递授权
- **WHEN** 工程仅允许 decimal 而拒绝 bigint
- **THEN** 诊断定位到 decimal 的实际依赖处，不能用入口别名绕过策略。
