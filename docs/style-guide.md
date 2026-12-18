# 代码风格与可读性指南

> 原则：可读性优先于“写得短”。规则服务于读代码的人，而不是编译器偏好。
> 语法事实见 [`./language-reference.md`](./language-reference.md)；标准库见 [`./stdlib.md`](./stdlib.md)；包管理见 [`./packages.md`](./packages.md)；热重载边界见 [`./hot-reload.md`](./hot-reload.md)。规格见 [`../openspec/specs/language-core/spec.md`](../openspec/specs/language-core/spec.md)。

## 1. 可读性优先

- 先让结构清楚：类型、函数、字段各归其位，再考虑省行数。
- 命名承担解释职责：名字本身能说清用途，少用无意义的 `a` / `tmp` / `data2`。
- 复杂表达式先落局部变量，再进入字符串插值或调用参数。
- 函数只做一件事；过长就按职责拆分。

## 2. 命名约定

| 对象 | 风格 | 示例 |
|---|---|---|
| 类型（class / struct） | `PascalCase` | `Player`、`Vec2`、`InventorySlot` |
| 函数 / 方法 / 字段 / 局部变量 | `snake_case` | `heal`、`player_name`、`current_hp` |
| 全局常量 | `UPPER_SNAKE_CASE` | `MAX_LEVEL`、`DEFAULT_SPEED` |
| 注解名 | `PascalCase`；点分名称的每段同样命名 | `@Test`、`@Equals`、自定义 `@App.JsonName` |
| 一方 Wang 源码文件 | 本仓库统一采用 `PascalCase`；策略或变体可用下划线分隔 `PascalCase` 段 | `DemoController.wang`、`ConditionHandler_Distance.wang`、`DemoController.test.wang` |
| 导入别名 | `snake_case`，不必与文件名相同 | `import "DemoController.wang" as demo_controller;` |

补充：

- 布尔变量 / 字段用 `is_` / `has_` / `can_` 前缀：`is_alive`、`has_armor`。
- 集合命名用复数：`tags`、`skills`；队列 / 列表保持类型语义一致。
- 注解按精确大小写引用，不做大小写折叠。参数键仍用 `snake_case`，既定选项值不改（如 `type = json`）。这是命名约定；内建行为以各实际入口为准。
- 这是本仓库的命名约定，不是语言限制；`condition_handler_distance.wang` 仍合法。清单显式声明入口；入口和路径导入按实际文件名拼写，包括大小写。工具不自动将旧文件名改写为新名称。
- 保留工具固定名称（如 `wang.toml`、`wang.project.toml`、`wang.lock`）和约定后缀（如 `.test.wang`、`.script.wang`）。

## 3. 统一用 `class`

Wang 用 `class` 作为唯一的数据类型概念，替代 Go 的 `struct` 理解负担：字段、方法、注解都挂在同一个 `class` 上。`struct` 关键字保留为兼容写法，解析结果与 `class` 相同，但新代码统一写 `class`。

纯数据类（字段以 `;` 结束）：

```wang
class Vec2 {
    x: float64;
    y: float64;
}

fn Len(v: Vec2) -> float64 {
    return Math.Sqrt(v.x * v.x + v.y * v.y);
}
```

带行为与注解的类：

```wang
@Component(priority = 10)
class Player {
    name: string;
    hp: int;

    fn heal(amount: int) -> int {
        self.hp += amount;
        return self.hp;
    }
}
```

选择判据只剩一条：**是数据或实体，就用 `class`**。需要方法就加方法，需要框架扫描就加注解；不再在 `class` / `struct` 之间做语义选择。

> 方法形参参与算术已可用；边界见 [`./language-reference.md`](./language-reference.md) §5.5。

## 3.1 条件写括号，类型写全称

`if` / `while` 的条件统一加括号，读起来先看到边界，再看条件本身：

```wang
if (player.hp > 0) {
    Io.Println("alive");
}

while (count < limit) {
    count += 1;
}
```

括号是普通表达式括号，解释器与 AOT 都按同一语义处理；不加括号仍兼容，但新代码统一加。

类型只使用 Go 风格全称：`int`、`int8`、`int16`、`int32`、`int64`、`uint`、`uint8`、`uint16`、`uint32`、`uint64`、`byte`、`rune`、`float32`、`float64`。`i8` / `i16` / `i32` / `i64` / `u8` / `u16` / `u32` / `u64` / `f32` / `f64` 等短名不解析，检查期报 `unknown type` 并提示对应全称，不要写短名。

```wang
let count: int = 0;
let ratio: float64 = 1.5;
let token: byte = 255;
```

指针 `*T` / `&value` 尚未实现，见 [`./language-reference.md`](./language-reference.md) §4.4；不要在文档或库 API 里提前写成可用。

## 4. 注解：Java 风格声明 vs Go 结构体标签

Wang 注解是编译期保留进工程元数据、可被 `reflect.*` 查询的声明式标记；与 Go 依赖结构体标签字符串的做法对比如下。

| 维度 | Wang 注解 | Go 结构体标签 |
|---|---|---|
| 表达力 | 支持命名参数与位置参数，值为 int / float / string / bool 字面量 | 单个字符串，约定 `key:"value"`，需自行解析 |
| 可反射 | 编译期登记进元数据，运行期 `Reflect.Has` / `Reflect.Get` 查询 | 运行期 `reflect.StructTag.Get` 解析字符串 |
| 可挂载位置 | class / struct、字段、函数、全局变量 | 以字段为主 |
| 可嵌套 / 叠加 | 同一目标可叠加多个注解；注解名可分层（如自定义 `@App.JsonName`） | 标签内多键值挤在一个字符串里 |
| 编译期检查 | 检查器登记注解元数据，可在编译期按目标查询 | 标签对编译器透明，拼写错误要到运行期暴露 |

### 4.1 游戏场景实例

下面的标签由业务自己定义，仅作命名示例。

```wang
// 实体组件：标记一个可被场景管理的节点
@Component
class Transform {
    x: float64;
    y: float64;
}

// 系统：声明更新阶段与排序顺序
@System(phase = "update", order = 10)
fn update_movement(dt: float64) {
}

// 字段：按固定频率做网络同步
class Enemy {
    @Replicated(rate = 20)
    hp: int;
}
```

读取方式：

```wang
Io.Println(Reflect.Has("Player", "Component"));
Io.Println(Reflect.Get("Player", "Component", "priority"));
```

## 5. 格式规范

### 5.1 缩进与空白

- 缩进 **4 个空格**，不混用 Tab。
- 一行只做一件事；运算符两侧留空格，逗号后留空格。
- 顶层项之间空一行；方法 / 字段在类型体内紧凑排列。

### 5.2 import 置顶

- 所有 `import` 集中在文件顶部，不穿插在函数或类型之间。
- 文件导入与包导入分开排列；别名遵循 §2 命名。
- 语句必须以 `;` 结尾：表达式语句、`let` / `var` / `return` / `import` 都不例外（见语言参考 §2.6）。

```wang
import "Helper.wang" as helper;
import mylib;

fn main() {
}
```

### 5.3 注解紧贴目标

注解写在被标注项上一行，**不隔空行**，让归属关系一眼可见：

```wang
// 推荐
@System(phase = "update", order = 10)
fn tick() {
}

// 不推荐：注解和目标之间被空白断开
@System(phase = "update", order = 10)

fn tick() {
}
```

### 5.4 控制流与嵌套

- 避免深层嵌套：能用提前返回 / 继续循环解决的，不要层层 `if` 套 `if`。
- 分支过长就抽成命名函数，主流程只保留骨架。
- 循环遍历集合统一用索引区间：**没有 for-each**，写法为 `for i in 0..xs.len()`。

```wang
var total: int = 0;
for i in 0..xs.len() {
    total += xs[i];
}
```

### 5.5 表达式与插值

- 插值 `{...}` 内只放简单取值；调用链长或含运算时先算成局部变量：

```wang
// 推荐
let label = "level {level}";
Io.Println("{label}");

// 不推荐：插值里塞复杂表达式
Io.Println("level {player.skills.filter(...)...}");
```

### 5.6 用 `wang format`

格式化统一使用 `wang format`，不使用 `fmt` 缩写：

```powershell
wang format .
wang format . --check
```

格式化器统一 4 空格缩进、清理行尾空白、折叠连续空行，不重排表达式或 import。跨行字符串、原始字符串与嵌套块注释保留内部空白，包括起始行末尾的空格和制表符。结束标记后的代码仍影响下一行缩进。脚本首行的 shebang 原样保留；混合 LF / CRLF 文件去掉末尾空行时不改上一行的换行符。

安全边界：写回前先用 parser 校验输入；语法错误文件直接拒绝格式化并返回非 0。格式化结果还会再次解析，只有通过才写回。

## 6. 反模式清单

1. **在循环里反复 `Json.Parse` 同一配置**：配置解析一次后存入局部 / 全局，不要每帧、每次请求重复解析文本。
2. **用 `hot var` 保存不可重建的非幂等状态**：hot 全局用于重载后需要保留、且可安全延续的状态；依赖随机数、外部句柄、单次订阅关系的内容不要标 hot。热更语义见 [`./hot-reload.md`](./hot-reload.md)。
3. **在方法里做过深计算**：方法只封装字段相关的薄逻辑；复杂规则下沉到全局函数或拆成小步骤。
4. **依赖 tag 漂移**：不要用分支头或可变 tag 当固定版本；锁定到具体 tag，并让 `wang.lock` 记录 commit，升级时显式换 tag。见 [`./packages.md`](./packages.md) §5。
5. **滥用可变全局当局部变量**：只在真正跨函数共享的状态上用全局 `var`；函数内临时状态走局部 `let` / `var`，避免全局表膨胀与重载状态混乱。
6. **单文件堆砌多个不相关类型**：按职责拆成模块文件，用 `import` 引入；一个文件只承载一个内聚的概念。
7. **深层 `if/else` 链与嵌套回调**：优先提前返回、拆分函数；把分支判断变成查表或独立谓词函数。
8. **把数组字面量当可变列表用**：`[1, 2, 3]` 是数组字面量；需要追加 / 弹出的动态集合用 `List.New()` 等容器构造器，方法表见 [`./stdlib.md`](./stdlib.md) §12。

## 7. 相关文档

- 语言语法与状态边界：[`./language-reference.md`](./language-reference.md)
- 包、依赖与锁文件：[`./packages.md`](./packages.md)
- 标准库函数与方法：[`./stdlib.md`](./stdlib.md)
- 热重载与 hot 全局：[`./hot-reload.md`](./hot-reload.md)
- 项目说明：[`../README.md`](../README.md)
