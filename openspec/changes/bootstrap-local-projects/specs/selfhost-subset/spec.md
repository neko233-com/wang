## ADDED Requirements

### Requirement: S19-local-project — 自举离线工程入口与依赖
子集编译器 MUST 直接从目录或 wang.toml 读取 package 的 name、entry、version、description、authors，默认入口 src/main.wang。支持 path 内联表与独立依赖表、按所属包根解析传递导入、引号导入沿用所属包。按需读取依赖，默认不联网。路径优先于 git；实际引用仅含 git 的包、未知构建配置与无法理解的清单必须在输出前拒绝。不得绕过原文件沙箱。

#### Scenario: 同名依赖隔离
- **WHEN** 根项目与其子依赖以相同的依赖别名指向不同项目，子包经引号导入使用其依赖
- **THEN** 各自调用所属项目的函数；未使用的不存在的路径不读盘，循环导入失败，第三代能从自身清单重建并产生同一份 C。

#### Scenario: 无入口库检查
- **WHEN** 启用 check 模式检查没有 main 的库
- **THEN** 校验所有声明和函数体，包括不可达代码；不要求可执行入口，不生成 C。编译和测试保留入口签名检查。

### Requirement: S20-project-policy — 自举项目模块约束
子集编译器 MUST 支持根项目的 modules.allow、deny 和 modules.profiles 名单，选择 profile 时替换 allow 并合并 deny，拒绝未知 profile。非空策略检查外部依赖和内置命名空间调用，内置源码包须经显式标准库目录或链接声明；源码中的命名空间调用仍需检查。

#### Scenario: 运行入口以外的禁用调用
- **WHEN** profile 禁止某调用或外部依赖，引用在无调用者的函数或传递依赖内
- **THEN** 生成前以 E_MODULE_DENIED、名称和来源文件报错，stdout 为空。

### Requirement: S21-library-collections — 自举真实外部库消费
自举编译器 MUST 支持 Map<string,T> 的 GetOr、Remove、Clear、Keys、Values 和 Set<string> 的 Add、Remove、Has、Clear、Len、Values。键值快照不随删除变化，迭代顺序按插入顺序，删除缺失 Map 键应报错。按需生成相关代码。

#### Scenario: 无宿主库的离线程序
- **WHEN** 以本地依赖使用 wang-cache 与 wang-guava，或直接构建它们未修改的测试
- **THEN** 种子与第三代编译器生成相同 C，独立程序和宿主的行为及通过数一致，不链接数据库或网络运行时。
