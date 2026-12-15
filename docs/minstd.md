# minstd：从检查点回放游戏整数序列

`import minstd;`，无外部依赖。适合复现一局的地图格子、生成位置等。**不是安全随机数**，不要用于密钥、账号验证、抽奖或高质量统计模拟。它不读取时间、全局随机源或其他玩家的状态。相同输入重复执行得到相同结果；不同初始状态不保证相互独立。

## 快速使用

```wang
import minstd;

fn main() {
    let draw = minstd.draw_below(2147483646, 1073741824, 3);
    if (draw.index < 0) { Panic("no spawn ticket"); }
    AssertEq(draw.index, 856088760);
    AssertEq(draw.consumed, 3);
    AssertEq(draw.state, 856088761);
    let next = minstd.draw_below(draw.state, 1073741824, 3);
    AssertEq(next.index, 232763009);
}
```

[生成点回放示例](../examples/replay_spawns.wang)把一个 30 位索引拆为横坐标、纵坐标和图块编号。第一次调用要经过两次拒绝。要从开头恢复第二个生成点，需跳过 **3 个原始状态**，不是跳过 1 个事件。

## 原始序列

- `step(state: int64) -> int64`：状态范围 1..2147483646，返回 `state * 48271 % 2147483647`。得到的整数既是这一步输出，也是下一步使用的状态。
- `advance(state: int64, draws: int64) -> int64`：一次跳过 draws 个原始状态，零步原样返回。使用模幂，常数工作空间，最多 63 轮，支持步数 9223372036854775807。每次乘法的两个因子均小于 2³¹。
- `rewind(state: int64, draws: int64) -> int64`：从当前状态往回走 draws 个原始步，接受的状态和距离与 advance 相同。乘数 1899818559 是 48271 模 2147483647 的逆元。两种跳转都不对步数取负，最多 63 轮；最大中间乘积 4611686009837453316，小于 2⁶²。
- 非法状态或负步数返回 **0**，不自动改用种子 1，也不对外部数字取模。原始序列采用 [48271 版 MINSTD 参数](https://eel.is/c++draft/rand.predef)，不是 16807 版。种子 1 的第 10000 步为 399268537。只对有效状态的原始序列承诺兼容，不保证与第三方分布或种子处理方式相同。

三个标量入口 step、advance、rewind 均通过编译器 `@NoAlloc`、`@Pure`、`@Deterministic`、`@NoPanic` 检查；仅 step 另有 `@NoBlock`。这些约束针对 Wang 函数体，不代表解释器、宿主进程或调用方不分配。见[效果契约](effects.md)。

## 有预算的下标

`draw_below(state: int32, bound: int32, budget: int32) -> Draw` 用于紧密存储的游戏状态。state、bound 分别限 1..2147483646，budget 限 1..64，范围均含端点。外来 int64 状态须先检查再缩窄；例如先用 `advance(value, 0)` 验证，非零时再转为 int32。三个返回字段均为 int32，结果按值传递。

| 情况 | index | state | consumed |
|---|---|---|---|
| 成功 | 0 到 bound−1 | 最后接受的原始状态 | 使用的原始步数，包括被拒绝的尝试 |
| 参数非法 | −1 | 输入值 | 0 |
| 耗尽预算 | −2 | 输入值 | 0 |

先推进一次，令 x 为新状态减一。在 2147483646 个候选中只保留从 0 开始、长度为 bound 最大整倍数的部分，返回 `x % bound`。尾部候选会被丢弃，不用直接取模凑数。这样每个索引在保留的候选域内有同样多的原像，**不**保证连续输出独立、每个种子都能在给定预算内成功，或失败后自选回退结果仍无偏。即使 bound 为 1，成功也使用一步。

失败不提交状态。预算不足时可从同一输入用更大预算重试；重复同一请求只会再次失败。达到 64 后应显式报告失败，而不是无限重试。此入口未声明 `@NoAlloc`；值语义不等于零分配。

### 在确定性函数中选择生成点

`draw_below` 声明了 `@Deterministic`。现在可以在受检函数内部完成有预算的采样，再按返回值决定是否从检查点重试，不必另抄随机算法。

```wang
import minstd;

@Deterministic
fn choose(seed: int32, budget: int32) -> minstd.Draw {
    return minstd.draw_below(seed, 1073741824, budget);
}

fn main() {
    let held = choose(2147483646, 2);
    let next = choose(held.state, 3);
    Io.Println(next.index); // 856088760
}
```

[完整示例](../tests/fixtures/deterministic-integer-draw.wang)在受检函数内读取三个字段并构造自己的值结果。把种子、上界和预算作为普通整数传入；这个效果证明不支持值结构形参。打印、调度和存档仍在函数外。见[编译期效果契约](effects.md)。

## 从末态倒带

若只保留了最后状态和每次调用的 `consumed`，按事件从新到旧倒带即可还原各个检查点，无需先求累计步数。[生成点示例](../examples/replay_spawns.wang)会从最后状态撤销两次生成，再向前重播，逐项核对两个结果的状态、索引和实际步数：

```wang
let middle = minstd.rewind(232763010, 1); // 第二次只用一步
AssertEq(middle, 856088761);
AssertEq(minstd.rewind(middle, 3), 2147483646); // 第一次有两次拒绝
AssertEq(minstd.rewind(middle, 1), 1964877853); // 退一个事件不等于退一步
```

耗尽预算的调用没有提交尝试，按其 `consumed=0` 倒带时有效状态不变。只凭末态无法确定事件边界，也无法识别给定步数是否超过实际历史。倒带只还原整数流，不撤销游戏对象或外部操作。见 [Windows 局部核对](../openspec/changes/rewind-minstd-streams/verification.md)。

## 逐帧对比，不只比较结局

[追逐场景](../tests/fixtures/minstd-chase-replay.wang)把种子 233 和时钟相位 2 显式传入记录器。每帧只消费一次 `minstd.step`，按 3、1、2 个 tick 循环。领跑者先移动，跟随者再根据**新**位置前进。两个位置都在 0 到 4095 之间，首帧即经过环形赛道的零点。

每个快照用一个 `int64` 保存随机状态和两个 12 位位置。10,000 帧全部计算完才逐行输出 `帧号:随机状态:位置编码`。最后一项除以 4096 取整数商还原领跑者，余数还原跟随者。帧号与已知相位唯一确定下一次时钟输入。这是可还原的完整场景状态，不是两个可能抵消的坐标和。

只有时钟函数与单帧函数要求 `@Pure @Deterministic`；快照列表和最终输出不在效果证明内。用[独立整数参考算法](../openspec/changes/verify-minstd-chase-checkpoints/validation.md)逐行定位首次偏差。这不是通用存档格式，也不代表所有 Wang 程序、浮点、调度或其他平台都可确定性回放。

## 存档和版本

直接保存有效 state 就能从下一步继续。也可以保存初始种子和累计的原始 consumed，并在累计前检查 int64 溢出。要复现游戏事件，还须固定算法版本、事件顺序、bound 和预算策略。不要将 Draw 的运行时布局当作存档格式。

新内置导入名为 `minstd`。已有同名外部依赖时，请在 `wang.toml` 中换用其他依赖键，并同步修改导入及限定名。原有 Random 和 Math.Random 不变。当前仅有 [Windows x64 局部证据](../openspec/changes/replay-minstd-streams/verification.md)，没有其他平台、Wasm 或发行验收。
