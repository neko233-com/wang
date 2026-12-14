## ADDED Requirements

### Requirement: S17-typed-arrays — 自举有类型数组
Wang 编写的编译器 MUST 解析前缀数组类型 [T] 和嵌套数组字面量，区分数组、List 与字节缓冲。字面量从标注、字段、返回类型、形参或非空元素推断类型；每个元素按源码顺序求值一次。下标支持有符号整数，不得先截断为 int32；数组别名共享可变元素，越界读写失败。支持 Len、Get、Set、Push、Pop、Clear、Insert、Remove、标量 Contains 与字符串 Join，Split 的结果为字符串数组。

#### Scenario: 上下文和嵌套
- **WHEN** 形参为嵌套整数数组，调用时使用含空数组和有副作用元素的字面量
- **THEN** 保留元素类型、顺序和别名，未提供类型的空数组、异构元素与非法写入必须在生成代码前拒绝。

#### Scenario: 大下标检查
- **WHEN** 数组只有一个元素，下标为 4294967296
- **THEN** 读取或写入均须失败，不可绕回第零项。

### Requirement: S18-calendar-cli — 真实标准库自举消费
第三代自举编译器 MUST 直接从 cli、cron、datetime 原有 Wang 源文件及其测试构建独立程序。提供严格十进制 ParseI64、按需的 ASCII 大小写转换与集合查找。不得改写包源码、依赖 Rust 执行测试或硬编码通过数。

#### Scenario: 字段和方法同名
- **WHEN** 遇到 CronSchedule.expression 与 expression() 或相同模式的普通类
- **THEN** MUST 按调用语法分别解析字段和方法，重复字段及重复方法仍报错。

#### Scenario: 测试计数和裁剪
- **WHEN** 独立运行三包入口测试与对应生成向量测试
- **THEN** 每份结果与宿主测试运行器一致，未使用的大小写转换和集合操作不进入最小程序。
