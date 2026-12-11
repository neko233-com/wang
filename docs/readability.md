# Wang 可读性与开发效率规范

本文是**可执行**的规则与度量口径，不是审美宣言。所有数字由 `scripts/readability.ps1` 产出，任何人可复跑核对。

## 1. 硬规则（代码评审必须拒）

| 编号 | 规则 | 判定方式 | 违规后果 |
|---|---|---|---|
| R1 | 单函数 ≤ 60 行（代码行，不含空行与纯注释） | `readability.ps1` | 必须拆分 |
| R2 | 函数体内控制流嵌套 ≤ 3 层（相对函数体缩进） | `readability.ps1` | 必须早返回或抽函数 |
| R3 | 单函数参数 ≤ 5 个 | `readability.ps1` | 改传结构体 |
| R4 | 每行 token 数 ≤ 12（提示级，不计违规） | `readability.ps1` | 拆分表达式 |
| R5 | 一个概念一种写法 | 人工评审 | 拒 |

**R5 的具体清单**（这是"好读"的地基，不是风格偏好）：

- 循环只有一种形态：`for` 遍历集合、`while` 条件循环；不允许 `for(;;)` 与 `while(true)` 混用表达同一意图
- 函数声明只有一种：`fn name(a: T) -> R { }`；不接受箭头函数、不接受两种返回写法
- 字段分隔符只有 `;`，语句用换行；不存在"这里能加分号那里不能"
- 无宏、无头文件、无 `unsafe` 块
- **`ptr` 是唯一受控例外**：只能出现在 FFI 绑定层文件内（`*_bindings.wang`），业务代码不得出现裸指针运算

## 2. 零生命周期标注（S2 生效后的目标）

用户代码**不写**生命周期/借用标注。编译器按作用域判定；判不出来的场景显式要求 `move` 或 `clone`，**不得静默插入隐式拷贝**。

对照口径（`docs/ergonomics.md` 有九份实测程序）：
- Wang 的"显式生命周期/借用标注数" = **0**（这是硬指标）
- Rust 同类写法含 `'a`、`&mut`、`.clone()` 补偿拷贝、`Arc<Mutex<T>>` 包装
- C++ 含 `&`/`*`/`std::move`/`unique_ptr` 显式所有权表达

## 3. 错误必须是编译期的，且三要素齐备

每条诊断必须含：**错误码** + **span（行列）** + **一行修复建议**。

当前状态（`docs/ergonomics.md` 实测 5 条真实错误）：**span 有，错误码与修复建议缺**。这是已知缺口，不粉饰。

目标格式：

```
error: [E_MOVE_AFTER_USE] value `mesh` was moved at line 12 and used again here
  --> src/game/scene.wang:18:9
   |
18 |     render(mesh);
   |            ^^^^ moved value
   = help: bind the result of `render` instead, or call `.clone()` if you really need two copies
```

## 4. 片段对照（三个真实片段）

三个片段对应两域的典型代码，均取自本仓真实实现，不是为文档编的示例。

### 片段 A：引擎帧循环（`BlackEngine/src/main.wang` bench 模式）

```wang
fn frame_once(scene: Scene, cam: Camera, img: Image, st: RenderStats) -> int64 {
    image.clear(img, 0x0d1117);
    image.clear_depth(img);
    render_scene(scene, cam, img, st);
    return image.frame_hash(img);
}
```

行数 6，嵌套 0，参数 4。这就是"能背下来"的帧循环：清屏 → 清深度 → 渲染 → 取指纹。

### 片段 B：编辑器面板（`BlackEngine/src/editor/editor.wang`）

```wang
fn feed_inspector(batch: Batch, e: Entity, x: int64, y: int64) {
    let rows = List.New();
    rows.push("Pos");
    rows.push("Rot");
    rows.push("Scl");
    let i = 0;
    while (i < rows.len()) {
        text_row(batch, x, y + i * 12, rows.get(i));
        i = i + 1;
    }
}
```

加一个 Inspector 字段的成本 = `rows.push("<字段名>")` 一行 + 数据源一处。目标态（S1 后）：写一个结构体 + 标个注解即可，不需手写 `feed_*` 胶水。

### 片段 C：服务器连接处理

见 `docs/server.md`。该片段在服务器车道交付后回填，**不预填占位数字**。

## 5. 度量基线（BlackEngine `src/`，实测）

| 指标 | 值 | 限值 | 结论 |
|---|---|---|---|
| 文件数 | 37 | — | — |
| 代码行 | 4982 | — | — |
| 函数数 | 137 | — | — |
| 函数平均行数 | 12.8 | ≤ 60 | 通过 |
| 最长函数 | 80（`run_mario::main`） | ≤ 60 | 违规 |
| 平均参数 | 1.91 | ≤ 5 | 通过 |
| 最大嵌套 | 4 | ≤ 3 | 违规 |
| 违规总数 | 10（R1×2、R2×1、R3×7） | 0 | 待清 |

**这 10 条违规的成因值得记一笔**：7 条是"参数 > 5"，源于 AOT 曾无全局变量、只能串参数传状态的权宜写法。S1（移动语义 + 确定性析构）落地后应改成传结构体，规则才真正立得住——**否则就是拿规则去追认历史**。

## 6. 复跑

```powershell
# 默认统计 BlackEngine/src
.\scripts\readability.ps1

# 指定目录与明细条数
.\scripts\readability.ps1 -Path ..\BlackEngine\src -Top 20 -All
```

退出码：`0` 无违规，`1` 有违规（可直接挂门禁）。脚本幂等：只读源码，不改任何文件。

## 7. 独立可读性验收（可执行，不是主观评价）

**方法**：另起一个**没参与实现**的 agent，只给它 `docs/language-reference.md` + 本文三个片段，让它独立写两段代码：
1. "给编辑器加一个拖动 gizmo 轴"
2. "加一个 `/ping` 处理函数"

**通过标准**：它写的代码能直接编译通过（`wang check`）。编译失败项逐条列出原因——失败原因是文档缺口还是语言缺口，必须分开算。

这条之所以可执行：如果一份语言文档 + 三个片段不足以外推写法，那"好读"就是自欺。
