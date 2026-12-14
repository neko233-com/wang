# module-trimming — 模块级裁切

## Purpose

按模块或内置能力域决定启用与排除。配置见 [module-gating](../module-gating/spec.md)。当前实际入口是 `build-bin --backend native --prune=...`；不要求用户配置函数级根、逐成员注解或额外的 trim 子命令。原生编译器可以在模块内部进一步优化，不能把优化细节变成用户的验收义务。

## Requirements

### Requirement: Module acceptance boundary
The compiler MUST treat a source module or built-in capability domain as the public trimming unit. The default native report SHALL identify each loaded module as included or excluded and show direct dependencies. A retained module MAY retain unused members. No gate shall depend on a precise count, spelling, or traversal path of individual functions.

#### Scenario: Enabled and excluded module
- **WHEN** the same app is built with and without an optional module
- **THEN** compare the module decision, unique module data or initialization effect, relevant runtime domains, actual output and artifact size; no per-function symbol audit is required

#### Scenario: Required dependency
- **WHEN** a reachable call, global, enum constant or reflection query requires an explicitly removed module
- **THEN** fail the build with a module diagnostic rather than silently restoring it or falling back to a VM bundle

#### Scenario: Optional diagnostic detail
- **WHEN** WANG_RETENTION_DETAILS is not exactly 1
- **THEN** omit the per-function and per-global tables and symbol inventories from the normal report; opting in to details must not change emitted code or trimming policy

### Requirement: T7-hosted-linux — Linux hosted 运行时按域裁剪
Linux hosted AOT MUST 仅链接所需运行时能力域及其依赖，musl 目标使用静态链接；不允许为未实现接口生成成功桩。编译选项变更必须使旧运行时对象缓存失效。

#### Scenario: Linux 整数程序
- **WHEN** 在配置 musl C 工具链的 Linux 上构建无插件的整数程序
- **THEN** 产物静态链接，未引用的 Windows 平台函数不导致链接失败，运行输出与解释器一致。

### Requirement: T8-posix-dispatch — hosted 系统分派
非 Windows 的 hosted Cranelift 目标 MUST 按操作域引用同步、时钟和文件入口，不得因为一处计时或原子量调用就保留 Windows 文件和网络分派，也不得用返回成功的空桩。

#### Scenario: 独立二进制
- **WHEN** 在 Linux musl 上分别构建只用原子量、只用时钟和使用文件读写的无插件程序
- **THEN** 三个程序均能静态链接运行，前两个不保留文件分派函数。

### Requirement: T9-network — 套接字按需链接
Linux native MUST 将网络窗口、网络常规调用、服务端和纯字节操作分开链接。仅用帧或 byte[] 的程序不得保留网络收发或服务端入口。

#### Scenario: 验证网络域
- **WHEN** 对比帧编码、字节、UDP 回环和 RPC 的静态 ELF
- **THEN** 前两者不携带网络域，UDP 无 RPC 服务域，RPC 有真实收发和服务能力。

### Requirement: T10-hosted-runtime — 日志、所有权与地址按需链接
Linux 静态产物 MUST 只在需要时保留日志、所有权、指针分配与外部函数解析入口。不得因一个整数控制块链接网络、文件或日志分派。

#### Scenario: 静态入口检查
- **WHEN** 分别构建 hello、纯整数所有权、仅分配指针和只写日志的程序
- **THEN** hello 不带这些能力域，其余程序只保留相关域及必要依赖。

### Requirement: T11-native-evidence — 模块与副作用
Cranelift MUST 保留启用模块的全局初始化副作用，并拒绝显式排除模块的可达引用。仅登记平台 ABI 不能自动拉入无关能力域。

#### Scenario: 同名后台任务
- **WHEN** 入口模块与被裁模块各有一个同名后台任务
- **THEN** 只按实际绑定的模块解析，入口任务仍正常执行，被裁模块不执行初始化。

### Requirement: T12-artifact-scope — 证据和作用范围
打包清单 MUST 分开记录模块策略、对象大小、最终映像大小、可观察导入库和追加宿主字节数。清单不记录源码、字面量或绝对源码路径。观察不可用不等于零依赖。模块报告不要求函数清单或符号表。

#### Scenario: 证据与剥离符号
- **WHEN** 读取无调试符号的二进制或附有插件宿主的构建清单
- **THEN** 对象定义、最终可见符号和宿主开销单独报告，不能用最终符号表缺失证明代码被剔除，也不将加载期库名当作全部动态依赖。

### Requirement: T13-pe-runtime — Windows x64 原生运行时节裁剪
自研 PE 链接器 MUST 在布局前从已发射的用户对象与 mainCRTStartup 出发，只保留经重定位或关联关系可达的运行时输入节。外部符号首个定义优先，静态符号按对象及节解析；代码、只读数据、函数指针、BSS 和异常展开记录参与闭包。仅存活重定位可引入外部函数、内建桩或 DLL。缺失的存活 Wang 入口必须报错，不能转为系统导入或回退 VM。固定基址、__ImageBase、输入对齐与重定位加数规则保持不变。

#### Scenario: 两份运行时与一个未用域
- **WHEN** 未使用的运行时节包含网络导入、未解析的 Wang 调用或自己的静态数据，另一个节跨对象引用本地数据及另一个函数
- **THEN** 前者不引入字节、导入和链接失败；后者的函数、数据及展开信息必须保留。复制运行时对象不能产生重复入口和展开记录。

#### Scenario: 产物清单
- **WHEN** Windows x64 自链成功
- **THEN** 记录运行时保留与省略的输入块数量、原始字节数、可观察的运行时能力域；外部链接不伪造同类统计，原始字节数不得冒充镜像节省量。

### Requirement: T14-pe-dispatch — Windows 宿主按域绑定
Windows Cranelift MUST 分开调用字节、文件、时钟与系统、子进程、同步、套接字、接收窗口、RPC 和帧编码入口。RPC 可依赖套接字，但反向不成立。字节数组和帧编码不得经通用分派拉入文件、进程或套接字。文件原始字节读取保留既有沙箱与显式长度规则。

#### Scenario: 仅处理数据与运行网络
- **WHEN** 分别构建整数输出、纯字节、读时钟、读文件、同步、编解码帧、UDP 与 RPC
- **THEN** 仅最后两者需要 Winsock；UDP 不含 RPC 服务入口，RPC 的收发、窗口与关停仍可用。

### Requirement: T15-projection — 反射与模块边界

显式裁剪与静态反射目标冲突或动态查询仍可能读取被裁模块的非空结果时，Cranelift MUST 以 E_TRIM_REFLECTION 拒绝生成，不得泄漏该模块元数据、重新绑定同名符号或降级 VM。字面量 Reflect.New 不得实例化明确裁掉的类型。保留模块内的反射实现及函数体是否同时保留是内部优化。

#### Scenario: 动态查询与裁剪
- **WHEN** 运行时提供目标名，其他静态参数筛选后仍有被裁模块的结果
- **THEN** 编译拒绝并指出模块；若其他静态选择器已排除全部被裁结果，允许编译。

### Requirement: T14 Lexical execution prefix

VM、Cranelift 和原生调用保留分析 MUST 使用同一个保守的已检查语句执行前缀。直接 return、已解析循环跳转或确定执行这些转移的普通词法块终止所在区域的继续求值；转移本身、操作数和清理仍保留。源码检查和 IR 查询继续使用完整语句。此规则不推断分支条件、循环是否执行或短路表达式。

#### Scenario: Call only after a definitive lexical transfer
- **WHEN** a call to an excluded module exists only in the suffix after such an unconditional lexical transfer
- **THEN** it does not retain a function or reject the native artifact; the artifact still excludes that module's bytes.

#### Scenario: Potentially live branch, return value, or initializer
- **WHEN** a reference remains an eligible continuation or is needed by a return operand or module initializer
- **THEN** the existing native retention and exclusion checks still apply.

### Requirement: Retain packed Windows runtime unwind records by live edges

For an unassociated multi-record runtime `.pdata` contribution the Windows x64 self-linker MUST distinguish a function's reverse unwind edge from a direct address of the table. An external definition or relocation in discarded input MUST NOT root that table or otherwise unreachable code, data, imports or unwind metadata. Generated user sections and associative groups retain their existing ownership rules.

#### Scenario: Unused networking code has a table reference
- **WHEN** a live entry and unused network function share an unwind table and only the unused network feature addresses that table, or the table has only an unused global name
- **THEN** the entry retains its own complete runtime-function record with original addends and matching unwind data
- **AND** the network function, private data, unwind record and Winsock import are omitted

#### Scenario: Live table reference or second owner
- **WHEN** a retained relocation addresses the packed table, including via an external provider
- **THEN** its original contiguous contribution and its entire transitive closure survive even if a single owner was reached first
- **AND** when multiple owners are independently live their records are retained once each and sorted by their final code addresses
