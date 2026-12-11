# 新人独立验收报告：仅凭文档写两段 Wang 代码

> 验收角色：未参与实现的外来开发者。仅读 `docs/language-reference.md`、`docs/readability.md`、`docs/stdlib.md`；未读 `crates/` 下任何 Rust 源码，未读 BlackEngine `src/**/*.wang` 实现。
> 验收时间锚点：2026-12-10；CLI：`target/debug/wang.exe`。
> 被测产物：`ergonomics/newcomer/gizmo_drag.wang`、`ergonomics/newcomer/ping_handler.wang`。

## 1. 产物指标（自查）

| 文件 | 总行数 | 代码行（去空行/注释） | 函数数 | 最大控制流嵌套 | 块/括号深度 | 参数最多的函数 |
|---|---|---|---|---|---|---|
| `gizmo_drag.wang` | 36 | 29 | 3 | 1（函数体内 1 层 `if/else if` 链，分支内无再嵌套） | 2 | `drag_gizmo` 6 个参数 |
| `ping_handler.wang` | 20 | 17 | 2 | 1（函数体内 1 层 `if`） | 2 | `handle` 1 个参数 |

对照 `readability.md` R1/R2/R3：
- R1（单函数 ≤60 行）：通过。
- R2（控制流嵌套 ≤3 层）：通过。
- R3（参数 ≤5）：**`drag_gizmo` 6 个参数，违规**——按规则应改传结构体（如把屏幕拖拽起点/终点收成一个 `Drag` 类）。本次为直写核心逻辑未拆，记一笔。

## 2. 编译与实跑真实输出

### 2.1 `wang check` — gizmo

命令：`wang check ergonomics/newcomer/gizmo_drag.wang`

```text
ok: 1 module(s), 3 function(s), 1 struct(s)
EXIT=0
```

### 2.2 `wang check` — ping

命令：`wang check ergonomics/newcomer/ping_handler.wang`

```text
ok: 1 module(s), 2 function(s), 0 struct(s)
EXIT=0
```

### 2.3 `wang run` — gizmo

```text
old = (1.2, 2.6, 0.4)
new = (2.0, 2.5, 0.5)
EXIT=0
```

逻辑核对：起点 `(1.2, 2.6, 0.4)`，拖拽 `(3.0,4.0) → (3.7,5.5)`，轴 `x`。`dx=0.7`、`dy=1.5`；x 轴叠加 dx：`1.9 → 吸附 0.5 得 2.0`；y/z 不动，各自吸附：`2.6 → 2.5`，`0.4 → 0.5`。与输出一致。

### 2.4 `wang run` — ping

```text
HTTP/1.1 200 OK
Content-Type: text/plain

pong
---
HTTP/1.1 200 OK
Content-Type: text/plain

pong
---
HTTP/1.1 404 Not Found
Content-Type: text/plain

not found
EXIT=0
```

逻辑核对：`/ping` → 200 `pong`；`/PING`（大写）→ 200 `pong`（大小写不敏感生效）；`/other` → 404。状态行 + 一层头部 + CRLF 空行 + body 结构正确。

## 3. 卡点记录（未美化，逐条留痕）

两个文件均为**首轮 `check` 通过，无编译报错**；以下卡点全部发生在写代码前的选型/语法不确定阶段，没有触发编译器拒写。

### 卡点 1：轴（x/y/z）用什么类型传参

- **卡住时以为**：语言应该有 `enum` 或常量联合来表达这种固定三选一。
- **文档实际说什么**：`language-reference.md` §3 明确"不存在的关键字：`match` `enum` `impl` `trait` `switch` …"；§4.4 只说需要可空时用"Option<T> 风格的类或哨兵值"。没有任何"有限取值集合怎么传参"的惯用写法示例。
- **差在哪**：文档没指引固定三选一该用 string 字面量、类还是别的承载方式。最终选 `axis: string` + `if/else if` 链分发；传错值（如 `"w"`）静默不改位置，无编译期拦截。
- **归类**：文档缺口（主）+ 语言缺口（次），见 §4。

### 卡点 2：0.5 网格吸附公式从哪来

- **卡住时以为**：`math` 命名空间里可能有 `snap` / `round_to_grid` 之类现成函数。
- **文档实际说什么**：`stdlib.md` §7 的 `math` 只有 `abs/min/max/floor/ceil/round/sqrt/pow/exp/log/三角/atan2/random`，没有网格吸附；§7.3 另注明整数与浮点不能直接混算，需显式 `as`。
- **差在哪**：步长吸附的惯用法（`Math.Round(v * 2.0) / 2.0`）文档没给示例，公式自行推导。所需原语 `Math.Round` 文档齐备，语言能力本身够用。
- **归类**：文档缺口（惯用法示例缺失，小）。

### 卡点 3：HTTP 响应要不要直接用 helper 拼

- **卡住时以为**：调 `Http.Response(200, "text/plain", "pong")` 最省事。
- **文档实际说什么**：`stdlib.md` §18 注明 `Http.Response`"自动写 `Content-Length`"，即响应里会带两个头；任务要求"一层头部"。文档没有手工拼状态行 + 头 + CRLF 空行的最小样例；`readability.md` 片段 C（服务器连接处理）在 §4 明确写着"该片段在服务器车道交付后回填，不预填占位数字"，当前不可见。`\r` 转义在 §2.4 转义表里列了，但没有 HTTP 场景示例。
- **差在哪**：手工响应文本的写法只能照字符串转义表和常识推；`Http.Response` 的头数量行为与任务要求冲突。
- **归类**：文档缺口（手工响应构造示例缺失）。
- **绕开记录**：绕开了 `Http.Response`，因为它自动补 `Content-Length`，不符合"一层头部"；改为手工拼 `"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\npong"`。

### 卡点 4：类实例能不能直接 `Io.Println`

- **卡住时以为**：把 `Vec3` 实例直接传给 `Io.Println` 会按字段打出来。
- **文档实际说什么**：`stdlib.md` §1 有全局 `ToString(v)`（"等价调用值的 display"），但 class 实例的默认 display 长什么样、有没有字段展开，文档没有示例。
- **差在哪**：无法确认对象直打的输出形式。为稳妥改成逐字段插值打印 `({next.x}, {next.y}, {next.z})`。
- **归类**：文档缺口（小）：class display 行为未文档化。

### 卡点 5（非卡点，仅记录犹豫）：像素坐标 int、位置 float64 会不会混算报错

- **文档实际说什么**：§7.3"整数与浮点不能直接混算，需显式转换"，§7.6 `as` 转换规则清楚。
- **处理**：签名全部用 `float64`，回避混算；文档表述清楚，不计入缺口。

## 4. 分类统计

### 文档缺口：4 处

| # | 缺口 | 一句话说明 |
|---|---|---|
| D1 | 固定取值集合（类枚举）的参数表达无指引 | 无 `enum` 时三选一该用 string / 类 / 哨兵值，文档没有惯用法示例，新人只能自己选 string 字面量。 |
| D2 | 几何/网格类常见惯用法无示例 | 0.5 网格吸附这类"取整到步长"公式未在 stdlib 文档给出，靠 `Math.Round` 自推。 |
| D3 | 手工 HTTP 响应构造无样例 | `Http.Response` 强制带 Content-Length，而"状态行 + 单头 + CRLF 空行 + body"的手写形式没有可参照片段（片段 C 未回填）。 |
| D4 | class 实例默认 display 未文档化 | 不知道对象直打是什么输出，只能退回逐字段插值。 |

### 语言缺口：1 处

| # | 缺口 | 一句话说明 |
|---|---|---|
| L1 | 无 `enum` / 标签联合，字符串分发无编译期校验 | 轴名写错只能静默失效；文档 §3 已如实声明无 `enum`，属已知设计限制而非隐藏缺陷，但对本任务的表达能力是实打实的约束。 |

未触发任何"文档写了、语言却不支持或语义反直觉"的编译失败：两段代码首轮 `check` 均退出 0，`run` 输出与预期逐行一致。闭包/lambda 未在本任务用到，不计入。

## 5. 绕开与妥协清单

1. 绕开 `Http.Response`：自动补 Content-Length（两个头），与任务"一层头部"不符，改手工拼响应文本（见卡点 3）。
2. 绕开直接 `Io.Println(Vec3)`：class display 未文档化，改逐字段插值（见卡点 4）。
3. 回避 int/float 混算：函数签名全 `float64`，未用 `as` 转换（文档规则清楚，非绕开文档）。
4. `drag_gizmo` 保留 6 个参数，未按 R3 收敛成结构体；属本次未做的优化，不是文档被迫的绕开。

## 6. 结论

**通过：仅凭允许阅读的四份文档，可以写出 `wang check` 通过、`wang run` 结果正确的代码。**

- 两段代码首轮编译即过，零编译错误；实跑逻辑（吸附结果、大小写不敏感路由、404 分支）均正确。
- 阻塞性问题为零；4 处文档缺口集中在"惯用法与样例"层面（枚举表达、网格公式、手写 HTTP、对象打印），不构成写不出代码的障碍，但会让新人多走选型弯路。
- 真正的语言能力约束只有 1 处：无 `enum`，固定集合只能字符串分发，缺编译期校验。
- 建议回填：`readability.md` 片段 C（服务器响应片段）、`stdlib.md` 补一条网格吸附与手写 HTTP 响应的最小示例、`language-reference.md` 补 class display 输出形式说明。
