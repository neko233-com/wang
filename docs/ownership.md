# 显式所有权原语：`rc` / `arc` / `weak` / `arena`

> 状态：解释器 `[implemented]`；native AOT 部分接入——`rc<T>` / `weak<T>`（存活路径）/ 帧 `arena` 已编译链接；`arc<T>` 与 `weak` 释放后变空的死亡路径仍 `[unsupported]`，`wang test --native` 对含这些构造的文件显式报 unsupported，不静默回退解释器。
> 本页只描述 S1 落地的运行时句柄；借用检查、所有权转移、生命周期标注属后续切片，见 [`ownership-model.md`](./ownership-model.md)。

## 1. 内存模型

Wang 本轮只有**单一引用计数**模型，**全语言没有 tracing GC**：

- 无环对象随最后一个强引用离开作用域即时释放；
- 强引用互持形成的环是**设计内泄漏**，存活到进程退出或所属 arena 销毁；
- 不做栈扫描、不做堆压缩、不做循环收集器；
- 编辑器/渲染临时数据走**帧 arena**；长期对象用 `rc`（单线程）或 `arc`（跨线程）。

## 2. `rc<T>` — 单线程强引用

```wang
let a: rc<int> = Rc.New(100);
let b: rc<int> = a.clone();        // 计数 +1
Io.Println("{a.get()}");            // 取内层值
let w: weak<int> = a.downgrade();  // 派生弱引用
```

| 方法 | 说明 |
|---|---|
| `clone()` | 复制强句柄，计数 +1 |
| `get()` | 读取内层值 |
| `strong_count()` | 当前强引用数 |
| `downgrade()` | 派生 `weak<T>` |

最后一个 `rc` 句柄离开作用域时，内层值释放**恰好一次**。

## 3. `arc<T>` — 跨线程原子强引用

```wang
fn worker(a: Arc<int>, rounds: int64, ch: Channel<int>) {
    var i: int64 = 0;
    while i < rounds {
        let c: Arc<int> = a.clone();
        i += 1;
    }
    ch.send(1);
}

let a: Arc<int> = Arc.New(1);
let ch: Channel<int> = Channel.Create(8);
// arc 句柄可经 Task.Launch 跨线程传递
let t: Task = Task.Launch(worker, a, 1000, ch);
```

- 计数用原子操作，可跨 `task.spawn` / `Task.Launch` 传递；
- 内层负载只允许**可拷贝标量、字符串、数组**；可变容器与对象句柄不能放入 `arc`；
- 方法与 `rc` 相同：`clone` / `get` / `strong_count` / `downgrade`。

## 4. `weak<T>` — 弱引用（唯一内置断环手段）

```wang
let w: weak<int> = a.downgrade();
let revived: rc<int> = w.upgrade(); // 存活：返回强引用
// 强引用全部释放后：
w.upgrade();                        // 返回空（void），不复活悬垂指针
```

- `upgrade()` 在强引用存活时返回强句柄；内层已释放时返回空值；
- 父 ↔ 子互相引用时，回指方向用 `weak<T>` 而不是第二个强引用，父释放后子即可被回收；
- `strong_count()` 返回存活强引用数（不含弱引用本身）。

## 5. 帧 `arena` — bump 分配，整帧一次性释放

```wang
let frame = Arena.Begin();
let r0: arenaref<string> = frame.alloc("tmp-a");
let r1: arenaref<int> = frame.alloc(42);
Io.Println("{frame.len()} {r0.get()}");
frame.end();                        // 整帧槽位一次性释放
```

| 方法 | 说明 |
|---|---|
| `alloc(value)` | 分配一个槽位，返回 `arenaref<T>` |
| `end()` | 标记帧死亡并清空全部槽位 |
| `Len()` | 当前槽位数 |

- 嵌套帧按 LIFO 顺序释放；
- `end()` 之后再通过旧槽位句柄 `get()` 会报运行期错误，不读已释放内存；
- 适合一帧内的临时对象，不需要逐个引用计数。

## 6. 类型规则

- `rc<T>`、`arc<T>`、`weak<T>`、`arenaref<T>` 进检查器，泛型参数报错风格与现有 `class` / `interface` 一致；
- **`rc<T>` 传给 `arc<T>` 参数必须在编译期报错**，不做隐式转换；反向同理；
- `weak<T>` 升级回强引用后才可取内层值。

## 7. 边界与未做项

- **本轮无借用检查器**：所有权转移、借用逃逸、生命周期标注是后续切片（S3），见 `ownership-model.md`；
- **native AOT 部分接入**：`rc` / `weak`（存活）/ `arena` 已接进 AOT 类型降级、builtin 与方法分派；`arc<T>` 跨线程句柄传输、`weak` 释放后 `upgrade()` 为空、arena 释放后旧句柄报错三条依赖析构时机或跨线程通道，native 后端尚无 drop glue 与 arc 通道传输，保持 unsupported；native 的强计数只是 clone 时手工自增，“归零、释放恰好一次”不由 native 强制，由解释器与 Rust 单测锁定；
- 环引用不会被自动回收；`weak<T>` 是唯一内置断环方式；
- `arc` 不可携带可变容器 / 对象句柄；
- 示例：`examples/ownership_rc.wang`、`examples/ownership_arena.wang`、`examples/ownership_arc.wang`。
