# Wang 基础契约

## Purpose
约束语言语义、内存、执行、兼容和工具的共同边界。覆盖旧文档中相反的别名、后端或无校验注解约定。不表示所有设计已就绪。版本、状态和逐项证据见 docs/foundation.md。

## Requirements

### Requirement: R1 类型身份与存储
编译器 MUST 按类型类别、模块限定声明和递归类型参数识别当前编译单元内类型；人类可读短名不得作为身份。struct MUST 是值，不得回退到 class。首版只接受一至四个 int32/float32 字段，按声明顺序，每字段 4 字节，对齐 4。class 对象布局不公开。

#### Scenario: 同名与不同布局
- **WHEN** 两个模块各声明 Point
- **THEN** 两个类型键不同；短名查询报告歧义，限定名查询只命中一个。布局哈希包含字段名、类型和偏移，不当作类型或存档 ID。

### Requirement: R2 共享布局
检查器、Cranelift 和布局查询 MUST 使用同一布局规则。向量 16 字节对齐。内部寄存器载体允许尾部填零，不能据此改变外部数据布局。

#### Scenario: 三个坐标
- **WHEN** 查询三个 float32 的 Vector3
- **THEN** size=12，align=4，字段偏移依次为 0、4、8；不能自动导出为 C ABI。

#### Scenario: 单精度表达式
- **WHEN** 把整数字面量传入 float32 参数并计算 (16777216 + 1) - 16777216，所有操作数都已解析为 float32
- **THEN** 按数值转换而非位解释，逐表达式及复合赋值舍入，VM 与原生结果均为 0。

### Requirement: R3 结构化查询
check --json、layout --json、symbols --json、ir --json 和 capabilities --json MUST 输出单个带版本的 JSON 文档。检查错误必须非零退出。查询不得运行入口、生命周期脚本或用户模块初始化。

#### Scenario: 原生能力未完成
- **WHEN** 请求不支持的引用类型布局
- **THEN** 不得猜测对象大小。能力清单区分部分支持、计划和已经实现。

### Requirement: R4 语句控制流
内部检查结果 MUST 能投影为带类型的语句 CFG，保留分支、回边、循环退出和返回边。该层不是可执行字节码，不对内部编号做跨版本承诺。

#### Scenario: continue 与 break
- **WHEN** 查询含 continue 和 break 的 while 循环
- **THEN** continue 指向条件块，break 指向循环外的后继，return 不产生后继。

### Requirement: R5 并发生命周期
主入口正常结束 MUST 等待已派生的任务和其后续派生任务结束，包括没有显式 Join 的 Task.Launch。等待本身不得释放仍由句柄引用的记录。

#### Scenario: 遗留任务
- **WHEN** main 派发一个延迟写出结果的任务并立即返回
- **THEN** VM 与原生程序都在最后一行结果写出后才正常退出。
