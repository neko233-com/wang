# 原生构建：按模块查看裁切结果

**适用于 Cranelift 的 `wang build-bin --backend native`，候选版本待验收。** 默认按源码模块和内置能力域验收，不要求列出或核对每个函数。模块标为 `included` 表示没有被显式排除，并不承诺它的所有成员都会生成机器码。编译器和链接器可以在模块内部继续优化。

## 查一个模块为什么出现

在仓库根目录，用 PowerShell 7：

```powershell
wang build-bin examples/hello.wang --backend native --no-plugins -o build/hello
wang run tools/retention -- build/hello/wang.pack.json
wang run tools/retention -- --list --imports build/hello/wang.pack.json
wang run tools/retention -- --why m0 build/hello/wang.pack.json
```

[查询工具](../tools/retention/README.md)用 Wang 编写。默认列出目标、模块数（纳入数 / 已加载数）、模块状态和产物大小。例如 `m0 hello.wang included`。用本次清单的模块编号查询 `--why m0`，不要按文件名猜测编号，也不要跨构建复用编号。工具从入口沿源码导入关系解释一条路径，不是运行时调用栈；已排除模块也可能出现在源码导入图中。与 `--why` 一起传 `--list` 可保留其他模块行。

`--imports` 展示直接导入的模块编号、包依赖和映像导入表里可观察到的库。工具只读取清单，不重新打开二进制，不能确认清单生成后文件是否被替换。 包依赖必须是 `[声明包名, 直接导入的模块编号]`；无效条目会报告其所属模块，不输出半份报告。合法的重复包边和原有顺序保留；这不是对映像、权限或链接结果的证明。

## 怎么验收裁切

1. 固定源码、目标、链接方式和插件设置，在不同输出目录分别构建含可选模块和排除该模块的版本。显式排除可用 `--prune=模块名`。裸名称仍按文件名去掉扩展名后、忽略 ASCII 大小写匹配；同名文件可能一起命中。要只排除一个已导入的直接依赖，用下面的包选择器。
2. 区分**请求**、**决定**和**产物行为**。核对模块状态与直接依赖，比较模块独有数据或初始化副作用、相关运行时能力域、导入库、实际输出、退出码和文件大小。未排除模块的全局初始化可能有副作用；不涉及被裁行为的业务输出应保持一致。不能只凭大小变化或找不到某个符号签收。
3. 如果可达调用、全局变量、枚举常量或反射查询仍依赖被排除的模块，构建应明确失败，不恢复该模块，也不回退 VM。模块授权在前端独立检查；被授权策略拒绝的导入可能在生成报告前就失败。

在明确的词法 return、break 或 continue 后不会求值的调用不产生原生保留边；返回操作数、初始化器和可能继续执行的分支仍参与保留。显式 `--prune=json` 也会拒绝仍要创建 JSON 根的隐式全局或反射字段默认初始化；只声明未构造的类型不触发这项检查，清单和 VM 的权限语义不变。见[共用词法执行前缀](checked-lexical-prefix.md)及[普通 Win64 GUI 对照夹具](../tests/fixtures/d06-native-trim/README.md)。

## 按已检查的直接依赖裁剪

例如，应用在 `wang.toml` 中声明 `day` 和 `night`，二者内部都叫 `palette`，入口都是 `src/lib.wang`。源码写 `import day as morning;` 时：

```powershell
wang build-bin . --no-plugins --prune=pkg:day -o build/night
```

- 用声明键 `day`，区分大小写；`morning`、`palette`、`lib` 都不是这条边的键。工程自身文件里的包导入也算直接边。多个键指向相同已检查包时，裁掉同一份入口和它的包内文件。不按文件夹、目录扫描顺序或装载编号猜身份。
- 保留其他包，包括传递依赖和内置库。一个外部包即使看起来只剩未用代码，也可能有独立初始化行为。裸 `--prune=LiB` 仍会匹配**全部**同名入口；可与新形式逗号组合，取并集。
- `pkg:` 是原生构建的显式选择器，不是权限语法。禁用导入（含传递导入）先报 `E_MODULE_DENIED`。仅依赖内部有此键、未导入、虚拟模块或跨包文件导入混用时，无法证明选中唯一独立源码包则拒绝。保留代码仍引用已裁目标也拒绝；不会改成 VM 包。
- 此处身份仅在同一次已检查源码图内有效。不把磁盘根或报告编号当成持久 ID，不为未锁定的路径依赖补造版本，也不证明工作树与远端一致。普通归档不传递该选择器。

## 默认清单字段

成功的原生构建在 `wang.pack.json`（`format = "wang-pack/1"`、`target = "bin-aot"`）里附加 `retention` 对象，不嵌入用户程序。显式 VM 包（`--backend vm`，`target = "bin"`）、Wasm 和归档不生成这个对象；原生失败不会自动生成 VM 包。每次成功打包重写清单，不合并旧报告。失败构建的目录不能作为新证据。清单含模块文件名和依赖关系，属于构建资料，不随产品默认发布。

| retention 字段 | 语义 |
|---|---|
| `format` / `granularity` | `wang-retention/1` / `module`。开启可选诊断也不改变验收粒度。 |
| `triple` / `plugins` | 目标三元组、是否开启插件支持。实际追加字节数见 `image.appended_bytes`。 |
| `requested_pruning` | 清单 deny 和裸请求转 ASCII 小写；显式 `pkg:KEY` 保留键的大小写。请求不是已删除模块的清单。 |
| `modules` | 按 `id` 排序的已加载模块。每项含文件名 `file`、直接导入编号 `imports`、包名与编号对 `packages`、`state` 和 `excluded`。未加载的包不在此表中。 |
| `reflection` | 只读元数据查询的静态折叠、动态查表与表大小统计。 |
| `object` | 实际 COFF / ELF / Mach-O 对象的 `file`、`format`、`bytes` 和 `sections`。 |
| `pe_runtime` | Windows x64 自链时的运行时输入块和能力域统计；其他路径为 null，旧报告可能无此字段。 |
| `image` | 最终文件名、格式、总字节 `bytes`、追加前 `linked_bytes`、附加字节 `appended_bytes`（含尾部描述）、节、导入库和常规符号表是否存在 `has_symbol_table`。 |

`modules[].excluded_by` 为实际裁剪原因之一（裸规则优先，否则取命中的首个字典序包选择器），未裁为 null；旧报告可能没有该字段。模块 `state = "included"` 对应 `excluded = false`，`state = "excluded"` 对应 `excluded = true`。入口编号来自外层 `entry_module`。旧版模块表未写 `state` 时，查询工具依据 `excluded` 还原状态。

- `sections` 每项提供 name、逻辑 size 和 file_bytes，后者不可用时为 null。头部、对齐、符号等并非普通节，节大小之和不要求等于文件大小。
- `image.imports.libraries` 仅保留可观察库名的末段。无法解析时返回 `image.imports.error`，不写虚假的空集合。这里不枚举延迟加载、运行时动态解析、无符号关联的依赖或附加宿主内部依赖；空列表不能证明静态链接。
- Windows x64 自链对非关联的合并 `.pdata` 展开表按函数记录判断保留。仅定义表符号或在已裁节中引用它，不会带回其他函数、私有数据或 DLL。存活代码或数据直接取表地址时仍保留整表及其依赖；关联 COMDAT 仍按组处理。统计按实际输入块计，一份展开表不会和拆出的记录重复计数。
- `pe_runtime.domains` 是由可识别的运行时桥接入口归类、去重得到的能力域，如 `fs`、`net`、`server`、`os`、`exec`、`sync`、`frame_codec` 和 `mixed`，不是全部 Wang 模块的副本。未识别的入口不计入域名列表。
- `kept_chunks`、`omitted_chunks` 分别计入保留和未保留的可映射运行时输入块，不包括用户对象、调试节、导入跳板；可独立选择的合并展开表按记录拆分计数。`kept_raw_bytes` 和 `omitted_raw_bytes` 只累计对应输入块的原始文件字节，不含 BSS、节间填充、头部、导入表或追加插件。**不能把 omitted_raw_bytes 当成实际节省的文件大小。**

## 反射与模块边界

`retention.reflection` 统计原生发射的八种只读元数据调用，不包含动态方法调用或对象构造。`folded_calls` 是无需运行时查表的调用点数（包括已知不可能命中的动态查询），`dynamic_calls` 是需查表的调用点数；都不是实际执行次数。`rows` 和 `table_bytes` 按相同二进制表去重，不含静态结果、代码、对齐和链接开销。

读取标签不要求保留对应函数体。若静态目标或动态筛选后仍可返回结果的目标来自显式裁剪的模块，编译报 `E_TRIM_REFLECTION`。可以收紧查询、换成字面量或调整裁剪策略。见[示例](../examples/reflection_schema.wang)。

## 可选诊断：仅排障时开启

只有**构建时**环境变量 `WANG_RETENTION_DETAILS` 恰为 `1` 才附加以下明细。它不改变产物生成或裁切策略，**不是模块验收门禁**。明细可能暴露内部名称，应仅作为诊断资料管理。

```powershell
$previous = $env:WANG_RETENTION_DETAILS
try {
    $env:WANG_RETENTION_DETAILS = '1'
    wang build-bin examples/hello.wang --backend native --no-plugins -o build/hello-detail
    if ($LASTEXITCODE -ne 0) { throw 'native build failed' }
    wang run tools/retention -- --why m0::main build/hello-detail/wang.pack.json
} finally {
    $env:WANG_RETENTION_DETAILS = $previous
}
```

- `functions`、`retained_count`、`globals`：记录函数发射决定与全局槽。函数原因有 `entry`、`initializer`、`caller`、`excluded`、`unreachable`。查询具体函数需要这组明细，旧版仅含函数表的报告仍可读取。
- `object.undefined` 与 `object.referenced`：对象声明的未定义符号与重定位实际引用的外部符号，二者不一定相同。
- `image.visible_wang_definitions`、可用时的 `image.imports.symbols` 和 `pe_runtime.kept_entries`：分别为映像可见的 Wang 定义、库名与符号名或序号对、保留运行时块内可识别的入口。运行时入口不是 PE 导出表，剥离、内联与折叠会影响符号观察。
- `reflection.targets`：类型、方法、函数或全局的检查器键，不记录查询实参和注解值。

参见[模块裁切规格](../openspec/specs/module-trimming/spec.md)、[清单生成源码](../crates/wang-cli/src/retention.rs)、[后端说明](aot-cranelift.md)及[回归用例](../crates/wang-cli/tests/cli_tools.rs)。
