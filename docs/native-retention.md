# 原生构建的保留路径与产物证据

**已写待验，适用于 Cranelift 的 `build-bin`。** 不改变正式 CLI 开关。成功的 native 构建在原有 `wang.pack.json` 里附加 `retention`，不把报告嵌入用户程序。清单包含内部函数名和模块文件名，应当作为构建资料管理，不随产品默认发布。

## 反射和函数体分别记录

`retention.reflection` 统计原生发射的八种只读元数据调用，不包含动态方法调用或对象构造。`folded_calls` 是无需运行时查表的调用点数（包括已知不可能命中的动态查询），`dynamic_calls` 是需查表的调用点数；都不是实际执行次数。`rows` 和 `table_bytes` 按相同二进制表去重，不含静态结果、代码、对齐和链接开销。`targets` 记录类型、方法、函数或全局的检查器键，不记录查询实参和注解值。

读取某个函数上的标签并不要求发射函数体。检查 `functions[].reason` 和 `object_defined` 判断函数是否留下。若静态目标或动态筛选后仍可返回结果的目标来自显式裁剪的模块，编译报 `E_TRIM_REFLECTION`。可以收紧查询、换成字面量或调整裁剪策略。不会因 `auto` 自动转为 VM。见[示例](../examples/reflection_schema.wang)。

## 查一个函数为什么留下

在仓库根目录，用 PowerShell 7：

```powershell
wang build-bin examples/hello.wang --backend native --no-plugins -o build/hello
wang run tools/retention -- --list --imports build/hello/wang.pack.json
wang run tools/retention -- --why m0::main build/hello/wang.pack.json
```

[查询工具](../tools/retention/src/explain.wang) 使用 Wang 编写。默认显示目标、发射函数数量和字节数。`--list` 列出函数键与决定；用本次清单的完整键查询 `--why`，不要假定模块编号跨构建稳定。`--imports` 展示对象重定位所指的外部符号及映像导入表可观察到的库。仅消费成功构建的清单，工具不重新打开二进制，不验证文件在生成后是否被替换。

## wang-pack/1 → retention（wang-retention/1）

仅 `target = "bin-aot"` 附带此对象。VM（含自动降级）、C++、Wasm、归档不生成它。每次成功打包重新写入清单，不合并旧报告。失败构建的目录不能作为新证据。

| 字段 | 语义 |
|---|---|
| triple / plugins | 目标三元组、是否开启插件支持。是否实际附加宿主看 appended_bytes。 |
| requested_pruning | 清单 deny 与显式 --prune 合并并转为 ASCII 小写的请求，不是最终删除证明。 |
| modules | 已加载模块的 id、文件名、直接导入的模块编号 imports、包名与编号对 packages、是否命中显式排除 excluded。不是加载器未打开的全部库清单。 |
| globals | 全局 key、module、是否带初始化表达式 initialized、是否保留槽位 emitted。未排除模块的初始化器即使无人读取也可能有副作用。 |
| functions / retained_count | 已检查的函数决定与进入 Wang 函数发射集合的数量。不含链接器桩和额外宿主入口。 |
| object | 实际 COFF / ELF / Mach-O 对象的文件名、格式、字节数、节、未定义符号 undefined 和重定位实际引用的外部符号 referenced。两者并非同一个集合。 |
| pe_runtime | 仅 Windows x64 自链提供运行时输入块统计；其他路径为 null，旧报告也可能缺字段。 |
| image | 最终文件名、格式、总字节 bytes、追加前 linked_bytes、附加字节 appended_bytes（含尾部描述）、节、imports、常规符号表是否存在 has_symbol_table、可见 Wang 定义 visible_wang_definitions。 |

每条函数记录含 key、module、symbol、reason、parent、object_defined 和 image_visible。后两项分别按对象与最终映像的可见定义查询编译器生成的符号名，Mach-O 比对时移除 ABI 前导下划线。**按名称观察不等于代码存在性证明**：符号名冲突、剥离、折叠、内联都会限制判断。工具发现对象定义与发射决定相反时报告不一致，不会据此签收裁剪。

- `entry`：入口。 `initializer`：parent 指向全局；`caller`：parent 指向函数。对初始化器和调用目标排序后广度优先遍历，记录第一次发现时的前驱，递归不会让路径成环。接口分派保守保留现有候选实现；路径不是动态执行轨迹。
- `excluded`：所在模块命中裁剪集合；`unreachable`：未进入可达集合。可达调用碰到显式排除仍须编译失败，不能报告裁剪成功。
- `sections` 每项提供 name、逻辑 size 和 file_bytes，后者不可用时为 null。头部、对齐、符号等并非普通节，节大小之和不要求等于文件大小。
- `image.imports` 提供 libraries 与 [库名, 符号名或序号] 对组成的 symbols；不带库名的记录使用空串。库名仅保留末段。无法解析时返回 error，不写虚假的空集合。这里不枚举延迟加载、运行时动态解析、无符号关联的依赖或附加宿主内部依赖；空列表不能证明静态链接。

## 裁剪边界

Cranelift 保留 ABI 签名目录，只在生成具体运行时调用时向对象声明对应导入。全局初始化、内存清理、取消检查和平台入口均可能引入用户源码未直接提及的引用。Windows x64 自链另从用户对象和运行时入口沿重定位边选取输入节；只把存活引用交给导入表。未调用的域不再仅因全域分派而引入，但同一输入节内的代码或数据仍可能共同保留。

`pe_runtime` 的 `kept_chunks`、`omitted_chunks` 分别计入保留和未保留的可映射运行时输入块，不包括用户对象、调试节、导入跳板；可独立选择的合并展开表按记录拆分计数。`kept_raw_bytes` 和 `omitted_raw_bytes` 只累计对应输入块的原始文件字节，不含 BSS、节间填充、头部、导入表或追加插件。**不能把 omitted_raw_bytes 当成实际节省的文件大小。** `kept_entries` 为保留的运行时代码块里可识别的外部 `wang_*` 定义，不是最终 PE 的导出表。用 `--imports` 一并查看；验收时独立核对未用数据、节、库依赖、真实大小及程序行为。

这不是通用 `--trim`、反射根配置或完整的类型与字符串裁切证明。参见 [module-trimming](../openspec/specs/module-trimming/spec.md)、[后端说明](aot-cranelift.md)及[回归用例](../crates/wang-cli/tests/cli_tools.rs)。
