# module-trimming — 静态可达性裁切（类 C# IL Linker）

## Purpose

> 范围：`wang build --trim` 的可达性闭包、根集合声明、反射安全诊断、产物符号验证。
> 不含：模块开关策略（见 [`../module-gating/spec.md`](../module-gating/spec.md)）、打包格式（见 [`../wanglib-packaging/spec.md`](../wanglib-packaging/spec.md)）。
> 显式模块裁剪见 module-gating M4/M9。这里的通用 `--trim`、反射根集合与报告另行验收，仍为 [planned]。

## Requirements

### Requirement: module-trimming 约束

模块裁切 MUST 以可达性为依据，并按下列约束报告被剔除的符号。

#### Scenario: 报告列出已裁掉的符号

- **WHEN** 报告列出已裁掉的符号
- **THEN** 产物中不得再出现该符号。

**module-trimming 约束与验证依据**

**总览**

| 需求 | 主题 | 状态 |
|---|---|---|
| T1-reachability | 从根出发的调用图/类型/注解闭包 | [planned] |
| T2-roots | `@root`、`[trim] roots`、`@keep` / `@keepmembers` | [planned] |
| T3-reflection-safety | `E_TRIM_REFLECTION` 编译期诊断 | [planned] |
| T4-report | `wang trim report --json` 保留/剔除清单 | [planned] |
| T5-proof | 产物符号与报告一致，`strings` 校验 | [planned] |
| T6-aggressive | 未引用内建（如整个 crypto）一并剔除 | [planned] |

**约束**

- **T3** `--trim` 下 `Reflect.New("Name")` 无法静态解析时必须编译期报错并列出候选类型；不得静默返回空对象。
- **T5** 报告声明剔除的符号 MUST NOT 出现在产物字符串表；反之亦然。
- **门禁**：hello 裁切 ≤ 0.15 MB；json+http CLI 裁切 ≤ 2 MB；裁切/不裁切 stdout 逐字节一致。

### Requirement: T7-hosted-linux — Linux hosted 运行时按节裁剪
Linux hosted AOT MUST 仅链接使用的运行时函数与数据节，musl 目标使用静态链接；不允许为未实现接口生成成功桩。编译选项变更必须使旧运行时对象缓存失效。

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

#### Scenario: 按符号验证
- **WHEN** 分别对帧编码、字节、UDP 回环和 RPC 的静态 ELF 运行 nm
- **THEN** 前两者没有网络分派，UDP 无 RPC 服务入口，RPC 有真实收发和服务入口。

### Requirement: T10-hosted-runtime — 日志、所有权与地址按需链接
Linux 静态产物 MUST 只在需要时保留日志、所有权、指针分配与外部函数解析入口。不得因一个整数控制块链接网络、文件或日志分派。

#### Scenario: 静态入口检查
- **WHEN** 分别构建 hello、纯整数所有权、仅分配指针和只写日志的程序
- **THEN** nm 中 hello 不带这些入口，其余程序仅保留对应能力。

### Requirement: T11-native-evidence — 按需导入及产物证据
Cranelift MUST 仅在实际生成对应调用或引用时声明运行时导入，不能因登记 ABI 就把整个运行时导入目录写入用户对象。可达扫描从入口和未裁剪全局初始化器出发，使用已解析目标；生成代码、保留原因与显式裁剪拒绝共用同一个闭包。全局初始化副作用不可因无人读取而消失。每个可达函数至少记录一条确定的无环根路径，区分未可达与显式裁剪。

#### Scenario: 纯整数入口及同名后台任务
- **WHEN** 只用整数输出，或后台任务与被裁模块中的函数同名
- **THEN** 对象不得因目录登记而声明未用的 JSON、数学、密码学、插件入口；仅跟踪实际调用的后台任务，不按名称后缀猜测另一模块。

#### Scenario: 根路径与递归
- **WHEN** 入口与初始化器各自调用不同函数，存在递归或多条同长路径
- **THEN** 路径可回溯到入口或具体全局初始化器，固定输入的选择稳定；未被使用的函数不进入对象定义，未裁剪全局初始化逻辑仍执行。

### Requirement: T12-artifact-scope — 区分各阶段证据
打包清单 MUST 单独记录模块导入关系、函数与全局的发射决定、对象大小与实际未定义符号、重定位引用、最终映像大小与可见导入库、节大小和追加的宿主字节数。不记录源码、字面量或绝对源码路径。无法解析的证据明确报错或标识不可用，不能视为零依赖。Wang 查询工具必须能解释指定函数的保留路径，拒绝其他后端和损坏的路径。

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
- **THEN** 记录运行时保留与省略的输入块数量、原始字节数、实际保留的运行时入口名；外部链接不伪造同类统计，原始字节数不得冒充镜像节省量。

### Requirement: T14-pe-dispatch — Windows 宿主按域绑定
Windows Cranelift MUST 分开调用字节、文件、时钟与系统、子进程、同步、套接字、接收窗口、RPC 和帧编码入口。RPC 可依赖套接字，但反向不成立。字节数组和帧编码不得经通用分派拉入文件、进程或套接字。文件原始字节读取保留既有沙箱与显式长度规则。

#### Scenario: 仅处理数据与运行网络
- **WHEN** 分别构建整数输出、纯字节、读时钟、读文件、同步、编解码帧、UDP 与 RPC
- **THEN** 仅最后两者需要 Winsock；UDP 不含 RPC 服务入口，RPC 的收发、窗口与关停仍可用。

### Requirement: T15-projection — 反射数据与函数体分离

Cranelift MUST 只为可达的只读反射调用发射数据，常量参数先过滤，完全静态的查询不引入动态查表入口。读取函数注解不应使函数体可达。显式裁剪与静态解析目标冲突或动态查询仍可能读取被裁模块的非空结果时，MUST 以 E_TRIM_REFLECTION 拒绝生成，而不是重新绑定同名符号、泄漏元数据或降级 VM。字面量 Reflect.New 不得实例化明确裁掉的类型。构建清单须分开报告元数据查询与函数体发射，不得写入用户参数和注解值。

#### Scenario: 只读取函数标签
- **WHEN** 主函数仅查询某个未调用函数上的一个标签
- **THEN** 目标函数体仍可剔除，其他标签值不进入对象，清单区分读标签与发射函数。

#### Scenario: 动态查询与裁剪
- **WHEN** 运行时提供目标名，其他静态参数筛选后仍有被裁模块的结果
- **THEN** 编译拒绝并指出模块；若其他静态选择器已排除全部被裁结果，允许编译。
