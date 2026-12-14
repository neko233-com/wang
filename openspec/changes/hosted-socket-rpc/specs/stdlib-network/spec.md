## ADDED Requirements

### Requirement: R8-hosted — Linux musl 原生套接字
Linux hosted native MUST 支持 TCP/UDP 句柄、地址、超时、文本、hex 与二进制窗口。监听器不能设置读超时；零和负值取消读超时。关闭后编号不得重用。非法句柄、类型、地址和窗口在访问缓冲或阻塞前诊断。

#### Scenario: 回环与错误
- **WHEN** 传输含 NUL、非法 UTF-8 的数据，清除读超时、读取 EOF 或重复关闭
- **THEN** 字节路径不改写载荷，TCP EOF 返回零，超时或重复关闭产生可定位诊断。

### Requirement: R9-native-parity — 原生句柄与消息一致性
Windows x64 和 Linux x86_64 原生网络 MUST 使用有类型、递增且关闭后不可复用的数字句柄，不得将迟到的旧编号操作转给新的连接。读超时不改变写超时，ms <= 0 取消。UDP 超长消息按窗口截断，文本读取采用有损 UTF-8，二进制路径保留所有字节。

#### Scenario: 关闭、重新分配与数据报
- **WHEN** 关闭第一个套接字，创建第二个，将长报文读入其子视图后再接收一条消息
- **THEN** 新编号大于旧编号，接收窗口以外字节保持不变，后一条消息单独返回，使用旧编号报错。
