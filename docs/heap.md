# heap：按键调整的稳定优先队列

[源码](../crates/wang-core/stdlib/heap.wang) 使用 Wang 编写，直接 `import heap;`，不需要 `wang.toml` 依赖。用于房间匹配、优先任务和[到期时间管理](timer.md)，不是内存堆或 GC 接口。

```wang
import heap;

fn main() {
    let jobs = heap.max_queue();
    jobs.push("export", 1);
    jobs.push("notify", 3);
    jobs.change("export", 3);
    let first = jobs.pop();
    if (first.ok) { Io.Println(first.key); } // export
}
```

## 接口

`min_queue()` 先取最小值，`max_queue()` 先取最大值。两者都返回 `PriorityQueue`。键是区分大小写的 string，允许空串。优先级支持完整 int64 范围。业务对象由调用方按键持有，队列不捕获回调或业务数据。

| 操作 | 语义 |
|---|---|
| `push(key, priority) -> bool` | 新增。重复键返回 false，不覆盖已有优先级。 |
| `change(key, priority) -> bool` | 改已有键；找不到返回 false。相同优先级时仍算成功。 |
| `peek() / pop() -> Item` | 查看 / 取走首项。 |
| `priority_or(fallback: int64) -> int64` | 非空取堆顶优先级，空时返回 fallback。只读标量，不创建 Item。 |
| `find(key) / remove(key) -> Item` | 查看 / 移除指定键。不会留下失效节点。 |
| `has(key) -> bool`、`len() -> int32` | 查询成员、当前数量。 |
| `clear()` | 清空节点与索引，重置序号。 |

`priority_or` 适用于只关心当前优先级的轮询。任何 int64 都是合法优先级，即使结果等于 fallback 也不能据此判断队列为空；需要区分时看 `peek().ok` 或 `len()`。

`Item` 含 `ok: bool`、`key: string` 和 `priority: int64`。空队列或键不存在时 `ok=false`，请勿用空字符串或 0 判断命中。返回的是独立快照，修改结果不会调整队列。相同优先级按登记顺序取出；调优先级保留原顺序，移除再加入则排在后来。序号达到 int64 最大值或条目数达到 int32 最大值时拒绝新增；排空后序号归零。

## 实现与边界

二叉堆用 List 存节点，Map 按键指向同一节点。移动时只修复下标，节点不反向引用队列。查看首项不遍历；一次调整沿树高移动，最多 O(log n) 次比较。**这不是整个操作的复杂度承诺**：解释器 Map 目前线性查找，含键查找或删除的操作最坏仍为 O(n)。队列占用 O(n) 空间。

单所有者使用，不提供线程同步。仅依赖字符串、整数、List 和 Map。没有平台权限、初始化副作用、反射保留项或其他包依赖。仅导入 heap 时不应装入 timer。见[边界与排列用例](../crates/wang-core/stdlib/tests/heap.test.wang)。[Windows 局部轮询对照](../openspec/changes/avoid-timer-poll-snapshots/verification.md) 不代表跨平台、裁剪或发布验收。
