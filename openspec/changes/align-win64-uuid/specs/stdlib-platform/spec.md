## MODIFIED Requirements

### Requirement: R1-uuid — UUID v4 / v7 [implemented]

`Uuid.New()` MUST 返回有随机位的 RFC 4122 v4 UUID；`Uuid.V7()` MUST 将 Unix 毫秒时间戳低 48 位按大端放在前六字节，并填入随机尾部。两者均输出 36 字符小写标准格式，版本分别为 4、7，变体最高两位为 `10`。源码 VM 与归档 VM 使用现有 VM 随机源。Win64 自链接程序每次调用 MUST 取得新的系统随机字节；系统接口不可用时必须报错而非回退到固定值。接口不保证唯一、严格单调或密码学安全。

#### Scenario: R1-uuid 场景

- **Given** `Io.Println(Uuid.New());`，**When** `wang run`，**Then** stdout 匹配 `[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}`。
- **Given** `Io.Println(Uuid.V7());`，**When** `wang run`，**Then** 第三段首字符为 `7`。

#### Scenario: Windows 三路标识符样本

- **WHEN** 同一合法程序分别用源码 VM、独立归档 VM 和 Win64 自链接 PE 连续生成 64 对 v4、v7
- **THEN** 逐个核对小写十六进制、连字符位置、版本、变体和 v7 毫秒时间窗；每路样本内检查 v4 与 v7 各自无重复且 v7 去掉时间后仍有变化，不要求三路字节相同或按生成顺序递增。

#### Scenario: Win64 系统随机源不可用

- **WHEN** Win64 的系统库加载、随机函数查找、取数或对应模块释放失败
- **THEN** 对每个成功加载的引用都先尝试释放一次，再以 `uuid: system random source unavailable` 失败，不交付空串、固定串或部分结果。
