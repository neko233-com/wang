# Wang 编写的子集编译器

> **编译器实验，非当前正式工具链。** [长期架构决策](implementation-policy.md)中的“自托管”默认指库、工具和 App；本文讨论的是独立的编译器研究，子集重建不作为业务交付前提。

> 当前开发版本尚未运行构建或测试。下方三代自举数字和哈希来自上一个候选，不能证明新实现可用。全局状态、数值扩展、日志、接口及 Mock、指针/外部函数和整数所有权句柄目前均为已写待验，统一验收顺序见 [总计划](../PLAN.md)。

`selfhost/compile.wang` 和 `selfhost/main.wang` 是两个不同的入口。前者静态检查多文件程序，输出有类型 IR 或 C11；后者执行历史求值样例。前者不调用后者，不将被编译的源码交给 Rust 前端，也不生成需要 Wang VM 的启动器。**该子集编译器已能从自己的 Wang 源码重建自身。** 这不表示 Rust 实现的完整 `wang` CLI 已经移植。初始种子由宿主 native 后端生成；后续每一代由上一代生成 C11，再由外部 C 工具链编译链接。

## 本轮自举扩展（已写待验）

- **Ptr / Lib**：主线程可传递原始地址，按字节偏移，用定宽读写、UTF-8 C 字符串和 UTF-16 读取。只为自有分配检查边界与释放状态。地址重用后无法识别旧别名；外部指针、函数地址和真实 ABI 必须由可信调用者保证有效。不是内存沙箱。
- **外部调用**：带库名的 extern 声明、显式 Lib 句柄和 Ptr.Resolve 按需加载。面向 64 位目标，按已检查的固定标量签名调用，缓冲区作为指针参数；最多 14 个参数、8 个浮点参数。无库绑定、可变参数、按值复合类型和回调不在范围。动态库依赖目标加载器，部分 POSIX 工具链另需链接 libdl；静态 musl 不能据此声称能加载动态库。无可达加载操作时不生成加载器。
- **所有权**：整数 rc、Arc、weak、arena 和 arenaref。表达式产生的临时引用在语句边界清理，局部引用按块逆序清理；返回前保留结果。弱引用不持有强计数，`Weak<int64>.Upgrade()` 对存活值返回 `Option.Some(rc)`，失效时返回 `Option.None()`。帧按索引读取，End 清空槽位，旧引用访问显式报错。任务仅直接移交 Arc；在启动前保留，并在正常完成或取消后、通知 Join 前释放。没有句柄的程序不生成专用清理栈。非整数负载、重赋值、全局、类字段或集合内的句柄仍不支持；这不是借用检查器，也不改变其他对象的进程级分配策略。

## 运行

在仓库根目录的 VS 开发者 pwsh 7.5+ 中执行：

```powershell
$w = (Resolve-Path target/debug/wang.exe).Path
& $w run selfhost/compile.wang -- examples/hello.wang ir
& $w build-bin selfhost/compile.wang --backend native --no-plugins -o target/bootstrap
if ($LASTEXITCODE) { throw 'stage 0 failed' }
& ./target/bootstrap/compile.exe examples/hello.wang c > target/bootstrap/hello.c
if ($LASTEXITCODE) { throw 'compilation failed' }
cl /nologo /std:c11 /O2 /TC /Fo:target/bootstrap/hello.obj /Fe:target/bootstrap/hello.exe target/bootstrap/hello.c
if ($LASTEXITCODE) { throw 'C build failed' }
& ./target/bootstrap/hello.exe
```

期望 stdout：`hello wang, total = 10`。生成 C 的过程只写 stdout；错误走 stderr 并以非零退出，先检查退出码再调用 C 工具链。被编译的文件及其相对导入需在当前工作目录的 fs 沙箱内。

## 离线工程与依赖

```powershell
$compiler = (Resolve-Path ./target/bootstrap/compile.exe).Path
& $compiler selfhost/project/wang.toml c --stdlib crates/wang-core/stdlib > target/bootstrap/next.c
& $compiler selfhost/gates/fixtures/project check --profile small --stdlib crates/wang-core/stdlib
# 以下两条需要独立的 wang-cache 工作树
& $compiler libraries/wang-cache check
& $compiler libraries/wang-cache test-c --entry tests/lru.test.wang > target/bootstrap/lru.c
```

- 输入目录等同于目录下的 `wang.toml`。显式 `.wang` 输入按单文件图处理，不向上查找清单。工程默认入口是 `src/main.wang`；`--entry` 相对工程根指定另一个 Wang 源文件。`check` 检查整张已导入的源文件图，不要求 main，成功只输出 `check ok`。
- 支持 TOML 子集：package 的 name、entry、version、description、authors，注释、裸键、单双引号单行字符串、可跨行的字符串数组；依赖用 `[dependencies]` 内联表或 `[dependencies.别名]`。path 相对声明它的包根解析，引号导入继承所属包；两个包可用同名别名指向不同库。只读取实际导入的依赖，path 优先于 git。仅有 git 的依赖被引用时报错，不下载、执行钩子或解析工作区。未知字段、重复键、循环和冲突归属均拒绝。
- 根清单的 `[modules]` 策略覆盖传递依赖；`--profile small` 用 `[modules.profiles.small]` 的 allow 替换基础 allow，deny 取并集。非空策略需显式允许外部包名、内置命名空间及 Assert 等全局原语。未调用函数中的禁用调用也报 `E_MODULE_DENIED`。标准包源码经 `--stdlib` 或显式链接提供，内部调用仍须通过检查。检查通过后才从入口裁去不可达函数与未用的运行时实现。
- `Map<K,T>` 支持 GetOr、Keys、Values、Remove、Clear；`Set<K>` 支持 Add、Remove、Has、Len、Clear 和 Values。键 K 支持字符串、有符号整数、bool 和 float64（正负零相等）。ReadOnlyList、ReadOnlyMap、ReadOnlySet 是共享只读视图；写入在编译期拒绝。键值快照按插入顺序，之后修改集合不会改变快照的成员顺序。删除不存在的 Map 键会失败，Set 删除返回是否存在。

## 显式源码包和测试入口

以下命令使用上面构建的种子，输入是仓库中已有的标准库和测试文件，不做源码拼接或替换。使用 PowerShell 7.5+ 的原生重定向，保留 stdout 的字节：

```powershell
$compiler = (Resolve-Path target/bootstrap/compile.exe).Path
$links = @('--package', 'binary', 'crates/wang-core/stdlib/Binary.wang',
           '--package', 'stopwatch', 'crates/wang-core/stdlib/Stopwatch.wang')
& $compiler crates/wang-core/stdlib/tests/Binary.test.wang c @links > target/bootstrap/binary.c
if ($LASTEXITCODE) { throw 'package compilation failed' }
& $compiler crates/wang-core/stdlib/tests/Stopwatch.test.wang test-c @links > target/bootstrap/tests.c
if ($LASTEXITCODE) { throw 'test compilation failed' }
cl /nologo /std:c11 /O2 /TC /Fo:target/bootstrap/tests.obj /Fe:target/bootstrap/tests.exe target/bootstrap/tests.c
if ($LASTEXITCODE) { throw 'link failed' }
& ./target/bootstrap/tests.exe
```

- 每个 `--package 名称 文件` 声明一条构建输入。仅在被导入时加载，路径相对于编译器工作目录；文件内部的引号导入仍相对于该源文件。显式链接与文件导入共享规范路径和可见性。未使用的链接不读盘，未绑定的裸包名报错。重复名称、空路径和重绑内置宿主接口 `fs`、`os` 均拒绝。单文件模式不读取清单，也不搜索系统目录。
- `c` / `ir` 从 `main` 出发；`test-c` / `test-ir` 合成独立入口，只调用入口文件中按声明顺序出现的无参、无返回值 `@test` 函数。没有测试时报错。生成程序运行到第一个失败断言即退出，成功时汇总实际运行数。`@platform("windows"|"linux"|"macos")` 紧邻 `@test` 时以生成 C 的编译目标决定是否跳过；不提供目录发现、并行或失败后继续。
- 缓冲区保存可变字节。赋值、参数、集合与 `View().Sub()` 共享存储，`Slice` 和字符串转换独立复制。下标赋值按宿主顺序先求右值，再求接收者和下标；显式 `Set` 调用按接收者、下标、值求值。UTF-8 转换拒绝无效序列。支持十六进制、非插值字节字面量与 Unicode 标量转义。`IndexOf` 返回字符索引而非字节位置。
- `float64` 支持十进制小数、有符号整数显式转入、同类型加减乘除、比较及下列 Math 函数。十进制数字支持 `_` 分隔及 `e` / `E` 科学计数法，指数允许正负号。支持浮点显示，浮点取余及直接转整数尚未支持。计时通过 C11 `timespec_get(TIME_UTC)` 读取毫秒墙钟，与宿主 `Time.NowMs` 的时间基准一致，不保证单调性。
- `sourceprune` 样例只读取大端字段。检查生成 C 有 `byte_get`，且没有写入、十六进制编解码、计时、集合、字符串替换、JSON、队列、SHA-256 表、整数绝对值及读文件函数。仅证明该输入的可达路径，不代表宿主 VM、所有原生后端或所有运行时符号都能裁剪。

## 模块、类型与执行顺序

1. `front/graph.wang` 加载文件，`front/symbols.wang` 按依赖优先、文件内声明顺序登记签名。编号不取决于机器路径或 Map 遍历顺序。支持显式 `pub` 和 ASCII 大写首字母导出，跨文件同名私有函数隔离。类身份使用声明模块的唯一标签，方法按接收者查找；不同模块同名类互不兼容。
2. `front/check.wang` 把后缀表达式转为有类型的有序树，给每个词法绑定分配独立槽位。检查所有函数，包括不可达代码。再从无参数、无返回值的 `main` 出发计算调用闭包。支持直接递归、前向引用和带文件别名的调用。
3. `front/ir.wang` 导出 `wang-ir/1`。头部给出入口标签；函数记录参数个数、返回类型和槽表（前 N 项为参数）；语句使用嵌套块，表达式是带类型的前缀树，字符串用 UTF-8 十六进制表示。它是可检查的文本输出，不是已稳定的字节码或加载协议。
4. `back/c.wang` 直接使用同一 IR。函数先声明后定义；有副作用的实参依源序生成临时量；逻辑运算以分支保护右侧；半开区间的上界只取一次。字符串带长度，字面量用逐字节转义，生成的标识符不引用用户输入。`back/runtime.wang`、`back/json.wang`、`back/codec.wang` 以原始字符串提供 C 片段。按可达调用选择片段，不需要外部模板。对象和动态缓冲区使用进程级分配区，退出时统一释放，不适合长期运行服务。

支持 `int8/int16/int32/int64/int`（int 为 64 位）、bool、string、void 返回、显式有符号整数转换、整数回绕和除零错误。未指定上下文且可容纳的小整数字面量采用 int32。支持 let/var、复合赋值、if/else、while、半开整数 for、break/continue、return、单参数 Io.Println、ToString 和简单局部名插值。沿用自举词法子集，不接受任意插值表达式或同一字符串中混用转义和插值花括号。

引用类型支持具名全字段初始化、读写字段、方法和隐式 `self`；支持嵌套 `[T]`、`List<T>`、`Map<K,T>`、`Bytes.FromString` 与字节索引。`bytes` 和 `byte[]` 解析为同一类型，包括集合元素；使用显式源码包链接可编译 `binary`。可使用原始字符串、字符长度、子串、分割、拼接等操作。仅实现编译器所需的签名，见 `front/intrinsics.wang`。

### 数组与标准库

- `[T]` 与 `List<T>` 在 IR 中分别记作 `A:T`、`L:T`，共用可变存储，静态类型不能任意互换。`Split` 返回 `[string]`。字面量可以从形参、字段、返回值或标注接收类型，如 `let rows: [[int64]] = [[], [1, 2]];`。无上下文的空数组报错。非空字面量以首元素为基础推断，不承诺完整宿主的数值混合规则。
- 数组元素依源码顺序只求值一次；传参和赋值保留别名。支持下标、Len、Get、Set、Push、Pop、Insert、Remove、Clear，标量 Contains 及字符串 Join。下标保留 64 位宽度，访问长度为 1 的数组时 `4294967296` 不会绕回 0。数组相等比较未支持。
- 字段和方法分别建表，`schedule.expression` 与 `schedule.expression()` 按语法区分。支持严格十进制 `ParseI64`。自举 C 的 ToUpper / ToLower 仅接受 ASCII，非 ASCII 大小写映射明确报错；普通字符串、分割和拼接仍支持 UTF-8。词法器在编译自身时实际使用字符数组。
- `cli` 是终端渲染包（颜色、表格、进度条），并非 Rust 编写的 Wang 命令行工具。测试包命令示例：`& $compiler crates/wang-core/stdlib/tests/Cron.test.wang test-c --package cron crates/wang-core/stdlib/Cron.wang > target/bootstrap/cron.c`。用前文的 C 编译步骤链接它后再运行。

### JSON、队列、数学与编码

- `json` 支持普通 `Json` 的 23 个自由函数与对应值方法，含带下标的嵌套路径、格式化和按键排序。赋值共享根；Get、Set、Push、Put 复制传递的子树。Has 区分缺失与显式 null，Get 缺失返回 null。Set 自动构造中间节点并为数组补 null；单次为一个数组补超过 1,048,576 项会拒绝。递归深度受限，解析拒绝未配对代理项、非法转义、尾随输入以及非有限数。
- `Json.Order` 使用独立的有序值，按字面量键访问。重复写入保留首次位置，嵌套对象赋值保持共享引用，Set 支持有序值、字符串、有符号整数、浮点和布尔。没有实现任意 `any`、与普通 Map 的互操作或 YAML。浮点读写使用 C 库和往返精度检查；未证明所有极端值、错误文案、资源上限都与宿主相同。
- `Queue<T>` 是可扩容的环形队列，支持 Push/Enqueue、Pop/Dequeue、Peek、Len、Clear。空队列读取报错。`string.Replace` 非重叠替换；空查找串按 Unicode 标量边界插入，保留嵌入零字节。
- `Math` 支持 Pi、Abs、Iabs、Min/Max、Imin/Imax、Floor/Ceil、Round、Sqrt、Pow、Sin/Cos/Tan、Atan2、Log、Exp；不支持 Random。使用 Unix C 工具链手工链接时把 `-lm` 放在生成文件后。不同平台的超越函数不保证末位完全相同。
- `Crypto` 增加 HexDecode、Base64Encode/Decode、Sha1/Sha256、Sha1Hex/Sha256Hex。带 Hex 后缀的摘要输入先解码为原始字节，输出小写十六进制。文本解码对无效 UTF-8 使用替代字符，不改变字节缓冲区 AsString 的严格校验。两种摘要实现与仓库 `runtime_types.c` 片段逐字核对。摘要向量不是完整加密库验收。

### 文件、系统与进程边界

不传标准库目录时，启动桥只有 `os.args`、`os.now_ms`、`fs.normalize/join/read_text` 等少量入口。它限定在当前工作目录，读取不超过 64 MiB 的 UTF-8 普通文件，拒绝自定义根。用 `--stdlib crates/wang-core/stdlib` 才加载真实的 fs、io、os；三代重建和标准库测试走这条路径，未调用的写入、子进程实现不进编译器。没有任意包搜索。

- 生成程序的文件接口按 `WANG_SANDBOX` 或启动时工作目录确定根。Windows 只支持本地盘符；词法归一化，检查各层链接和重解析点，lstat 和删除可操作末端链接本身。默认允许读、写、遍历，删除需显式授权。禁止删除或重命名根，测试设根只允许收窄且不能有未关闭句柄。文件能力按打开时检查，进程内咨询锁不等同跨进程锁。原子写在同目录独占建临时文件、刷新后替换。递归枚举最多 512 层，不跟随链接；并发换目录等外部竞态不属于强隔离保证。
- 流支持二进制读写、定长分块及 seek；`io.async_*`、聚合写与 watch 保持原包的同步语义。文件句柄、环境和进程接口不开放给工作线程。不要用此编译器执行不受信任的源码。
- `os.exec` 仅供可信程序。显式工作目录需在根内；程序不经 shell，继承宿主权限，标准输入为空。Windows 使用无控制台进程和并行管道，POSIX 使用 posix_spawnp 和临时匿名输出文件。两路分别解码，保留非零退出码，启动失败返回 -1；无超时。进程接口不是系统沙箱。

### 泛型特化

具名函数的类型参数从调用实参推断，泛型类可以用字段推断或显式类型，实例方法使用类的类型参数。确定性实例表按声明和规范类型缓存，递归调用可复用同一实例；最多 256 个实例，超限编译失败。未实例化的泛型体不做完整类型检查。方法自己再声明类型参数、约束、动态擦除和异构实参不在子集内。宿主泛型仍按原有擦除语义处理，不能把特化结果外推到整个语言。

未覆盖完整重载与数值转换、热更全局迁移、完整 TOML、工作区与远程依赖、完整泛型、完整浮点和无符号运算、异常与完整异步调度。完整语言的类型检查、标准库、工具链和宿主 ABI 仍由 Rust 版提供。

### 接口与 Mock（已写待验）

`interface` 只接受方法签名。类通过 `implements` 显式实现一个或多个接口；按模块限定名和参数、返回值的实际类型检查。接口值通过形参、返回值、字段和列表传递后，仍按接收者的类编号分派，保留原对象身份。动态分派表保守保留声明了对应接口的实现方法。无泛型接口、接口继承、默认实现或结构化转换。接口方法是对外契约；通过具体类直接调用仍检查方法的可见性。

`Mock.Set` 覆盖同名值；`Get`、`GetI64`、`GetBool` 检查存储类型，键不存在与值类型错误分别拒绝。其他值可用 `Has` 检查注册状态，没有隐式类型转换。`Clear` 清理注册表；各测试独立，工作线程不可访问。不会自动替换函数调用。

### 全局状态与日志（已写待验）

顶层 `var` 和 `let` 需要初始值；支持类型标注或按序推断，前向读取必须有类型标注。全局槽按模块分配，先为所有槽置零，再按模块依赖后序和文件声明顺序求值。局部遮蔽优先，导入模块的可见性和可变性仍生效。全局读取先取快照，避免后续实参修改前一实参的标量值。即使结果未被读取，初始化器也可能产生副作用，必须保留。每个实际执行的测试重新初始化绑定和日志配置。工作线程经辅助函数间接访问也会被拒绝。此能力不是 `hot var` 热更迁移。

`uint64` 支持从有符号整数显式转换、同类型运算和比较、十进制显示；混用非字面量的有符号值要求显式转换。十进制整数字面量仍以有符号 64 位上界检查，其他无符号宽度、容器键和通道传输尚未覆盖。

`Log` 支持 Trace、Debug、Info、Warn、Error、InfoFields、Event、Configure、SetLevel、SetFormat、SetLogger、SetAppender、SetClock、SetMaxLines、Level 和 Flush。先求实参，再检查级别、格式化模板。模板参数限字符串、布尔、受支持的整数、float64 和普通 JSON。结构字段按普通 JSON 键序输出。控制台按级别分流，文件采用 UTC 日期和编号，按整条记录的 UTF-8 字节数或条数轮转，保留数上限 65,536。仅主线程可用，不提供跨进程锁。文件目标受自举沙箱路径和写权限约束；只写控制台且未调用 Configure 时不生成文件后端。未使用日志时不生成记录器。

### 与完整工具链的差距

自举编译器可检查并实际消费 binary、datetime、cron、cli、stopwatch、server、sync，以及通过标准库目录解析的 fs、io 和 os。四个独立库 cache、guava、mysql、redis 须从各自检出目录读取；mysql 导入 binary，需显式传入 `--stdlib crates/wang-core/stdlib`。

### 自举套接字和 RPC

- 自举 C11 支持 [Net 的 18 个同步接口](net.md)，包括直接读写 byte[] / memview、TCP 完整发送、单次读、EOF、UDP 截断、文本有损解码、hex 与清除读超时。Net.Close 不幂等，编号不复用。失败为生成进程诊断，不是 VM 的可恢复错误信封或调用栈。地址解析交给系统，未覆盖全部 IPv6、DNS 和跨主机情形；不含 TLS 或 WebSocket。
- server.wang 使用 10 个 Sys.Server 入口。每个连接由独立线程处理，短周期等待可读写状态，不用短超时丢弃半帧。关停先停止接受、按单调时间排空，超时后工作线程中断读写并自行注销。只用小端帧编码时不引入网络或工作线程。Windows 使用 MSVC/Winsock，POSIX 服务端链接使用 `-pthread`。没有通用线程调度器。
- 2026-12-13 在隔离的 Linux x86_64 musl 容器用自举生成的两个独立客户端跑通未修改的 `tests/live.wang`：Redis 7.2.9 覆盖长 UTF-8、SCAN、空值、哈希、列表和 pipeline；MySQL 8.4.13 覆盖文本、预处理、二进制、NULL、事务、错误后恢复、300 行及认证切换。服务仅限临时回环，不证明 TLS、生产认证或所有版本兼容。
- 长于 4095 字节的字面量使用静态字节数组，避免严格 C11 编译器拒绝自举源码中的大段运行时。整数转换 ParseI32 检查上下界。

### 具名任务、通道与 sync

- `Task.Launch(fn, ...)` / `Task.LaunchWith(token, fn, ...)` 的目标为本文件函数或导入文件的公开函数；不是函数值、闭包或方法。先检查可见性和签名，再由可达目标生成静态入口。每次启动创建一个系统线程，不是协程池。POSIX 链接加 `-pthread`。线程之间只传递有符号整数、float64、bool、字符串、并发句柄和这些值的数组；数组逐层复制，句柄共享。工作线程的传递调用拒绝 Net、Sys.Server、fs 和 os.args，不能并发操作尚未同步的宿主表。
- 通道须提供元素类型。`Channel.Select` 支持同类型通道数组，返回首个就绪下标而不消费；`TryReceive` 结果用 `Reflect.IsType(v, "void")` 判空，再用 `as` 取精确元素类型，不是完整 Any。关闭可排空，阻塞发送到已关闭通道报错。任务取消在语句、循环、通道、SleepMs 和 Join 等等待点协作生效；不是强制中断，持锁时取消不会替用户释放业务锁。应在主函数退出前 Join。进程级 arena 不在运行时回收已结束任务。
- `--stdlib crates/wang-core/stdlib` 直接读取 `sync.wang`。34 个 `Sys.Sync*` 入口按同步原语族裁剪，返回含 ok、kind、message、path、value 的 JSON。当前使用进程级监视器、单调时限和条件通知；所有原子内存序都按强序执行，不承诺无锁。只使用原子操作不生成线程启动或通道代码。

## 验证与证据

```powershell
pwsh -NoProfile -File ./selfhost/gates/compile.ps1 -WangBin ./target/debug/wang.exe -Conformance
pwsh -NoProfile -File ./selfhost/gates/stage_fixedpoint.ps1 -WangBin ./target/debug/wang.exe
# 使用已配置的 musl 交叉工具链和 Kiri
pwsh -NoProfile -File ./scripts/verify-hosted-linux.ps1 -Full -Conformance
```

### 上一候选的三代重建（2026-12-13，历史记录）

宿主 Cranelift 种子曾在泛型特化时错误复用来自 `base.label` 的字符串，导致生成 IR 或 C 时崩溃。现在仅在局部缓冲区保持独占时原地追加，读取后保守地按共享处理；分支和循环通过 SSA 传递标记。字符串插值首段若是借用值，也会先复制。回归覆盖字段、集合、循环快照、右侧调用、重复引用和中文插值。

入口门禁还用宿主 VM 和 Cranelift 分别执行 `tests/json_paths.test.wang`、`tests/replace_unicode.test.wang`、`tests/eval_order.test.wang`、`tests/channel_try.test.wang`、`tests/bool_slot.test.wang`、`tests/string_alias.test.wang`、`selfhost/gates/fixtures/buffers/main.wang` 和 `selfhost/gates/fixtures/arrays/main.wang`，比对 stdout 原始字节。`fixtures/array_bounds` 的七例在两个宿主后端及种子、第三代生成的程序上分别验证，覆盖大下标读写、Get、Set、Insert、Remove 和空 Pop。`fixtures/substr_bounds/main.wang` 覆盖负起点、负长度和起点越界，均要求退出 1、诊断原因正确且 stdout 为空。`fixtures/json_input` 的验收范围为运行时 JSON 参数：转义、控制字符、路径删除、9 种非法文档及 2 个非法删除操作。

1. `compile.ps1` 在 VM 和 native 下分别运行编译器，核对十三个样例的 IR、C 和最终标准输出，再检查 71 个编译负例的退出码、诊断与空 stdout、5 个链接与入口错误以及 16 个生成程序运行时错误。
2. `rebuild.ps1` 复制编译器、解释器、自解析工具、十个包和测试输入源码到独立工作目录，不复制宿主程序或预生成 C。编译器运行时禁用工具搜索路径，C 编译和链接由外层脚本执行。以 `selfhost/project/wang.toml` 驱动三代，第一代的 C 还要和直接指定 `selfhost/compile.wang` 时一致。种子生成第一代，第一代生成第二代，第二代生成第三代。每轮使用相同工具、选项及编译路径，比较 C 和本机二进制的字节。
3. 第三代重新编译十三个样例，再构建子集解释器和自解析工具。解释器核对 17 个求值样例，自解析工具核对 22 份摘要。重跑 71 个编译负例，另拒绝类型不符、私有方法越权、越界路径和非法 UTF-8。
4. 独立运行 29 份标准库测试文件：binary 4 项、stopwatch 260 项、cli 771 项、cron 773 项、datetime 519 项、server 772 项、Net 3 项、sync 522 项、task 1 项、fs 274 项、io 74 项、os 12 项和 bytes 9 项，共 3,994 项。另核对通知、通道、布尔传参、字符串别名、网络、文件和进程、只读集合、求值顺序、整数边界与编译器前端的定向回归。Linux 另跑 `tests/hosted-posix.test.wang`。每份测试都用种子和第三代对照生成的 C，再运行第三代产物。计数与宿主比对，不额外加入仓库总数。将临时包副本的 `read_le` 改成固定返回 0，第三代重新编译测试并确认 `field_vectors` 实际失败。
5. 默认用同名依赖工程验证输出 42，检查 20 个清单、策略和链接错误。若本地有两个独立库，Windows 编译门禁加 `-WithLibraries`，Linux 完整门禁加 `-Libraries 'wang-cache,wang-guava'`。组合程序应输出 `actor_id`，生成代码有集合操作但没有时钟读取。第三代还会检查两个库，逐个编译执行原始测试文件（cache 9 项、guava 6 项）。加 `-WithProtocolLibraries` 检查 mysql 8 项、redis 6 项；Linux 同时选择 `wang-mysql,wang-redis` 时启用。离线协议测试与连接真实服务端的 `tests/live.wang` 分开验收。
6. 另有两份普通 JSON 路径与替换测试（共 4 项）以及 32 个 JSON、队列、编码、十进制与网络错误输入。后者用种子和第三代分别生成同一 C，逐案验证退出码、诊断和空 stdout。
7. `-Conformance` 递归枚举整个 `tests/conformance`，给每个文件生成独立测试入口。逐一核对生成入口与声明的函数名、顺序、UTF-8 长度和调用目标唯一性；检查种子与第三代 C 字节一致，再用第三代 C 链接、执行并与 VM 成功数比对。向量套件用 /Od 或 -O0；重建工具和定向样例仍为优化构建。基线为 83 个文件共 51,968 例，不是整个仓库或整门语言。可选外部库、标准包和重复后端结果均不另加到全仓总数。
8. 仅在临时副本里把一条诊断改成随机值。用第三代编译修改稿，要求新编译器报告该值，并能从修改稿再次生成相同 C。这样能识别只重放固定输出而不处理源码的实现。

本轮第三代编译器在 Windows x64 构建并执行 134 个测试文件共 56,031 项，在 Kiri Linux x86_64 构建并执行 135 个文件共 56,033 项。差异仅为 Linux 专用的两项 POSIX 回归。数字包含四个已检出的独立库，不是全仓测试数。另在 Windows 用第一代对 tests、examples、crates 下的一致性目录以外测试和这四个库逐文件尝试：76 份中 63 份可编译执行（4,103 项通过），1 份仅有 Linux 用例而跳过，12 份仍无法编译，涉及全局变量、日志、数学、接口和 Mock、指针、所有权等。两组有重叠，不相加。

| 三代相同的产物 | SHA-256 |
|---|---|
| Windows x64 和 Linux x86_64 生成的 C | `941ccb61e20d3caaef82c909dc9bfbd3a56aa128da48155ac27e7f402b121a34` |
| Windows x64 / MSVC，EXE | `5c7d1c1b00c08fa2bc340dd50a163e551173aa115dadeb31d6c51f1c2ddbe6ee` |
| Kiri Linux x86_64 / GCC，静态 musl ELF | `dc512a3a12c10f8635cb03a1177c84728a105e9d1ef8de1635788ba0f6bf8b0d` |

哈希对应这次源码和工具链，不保证不同工具链或不同系统的可执行文件相同。子集编译器、子集解释器、自解析工具、十个包的入口测试、Net、RPC、任务与同步回归、集合传参、字符串别名以及缓冲区、数组、项目、泛型、文件和子进程等共 39 份 C，另有一致性套件 83 份 C，均在 Windows 上用 Zig 交叉编译、链接为 macOS ARM64 Mach-O 可执行文件并核对文件头；未在 Apple Silicon 运行，不算原生通过。
