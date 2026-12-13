## ADDED Requirements

### Requirement: R8-posix — hosted 文件和进程边界
Linux hosted native MUST 按沙箱根解析路径及文件祖先，拒绝越界读写、空路径和符号链接重定向。流、文件操作与环境接口遵循既有信封。命令行参数由宿主 main 传入，不包含 argv[0]。

#### Scenario: 参数与数据
- **WHEN** 在 Kiri 的 Linux 进程中传入含空格、空串和 Unicode 的参数，读写含零字节文件
- **THEN** 参数列表按原始顺序保留，二进制文件按长度往返，非法路径有明确失败结果。

### Requirement: R9-spawn — Linux 原生子进程
Linux musl native 的 os.exec MUST 沿用解释器的直接 argv 语义，不拼接 shell；继承或指定子进程工作目录，标准输入接空设备，并发排空标准输出与错误。该接口运行受信任的程序，不承诺子进程处于文件 API 的沙箱中。

#### Scenario: 非零退出与启动失败
- **WHEN** 启动子进程传入空参数、空格与非 ASCII 字符，或指定一个不存在的命令
- **THEN** 参数与两路输出保持独立，非零退出码原样返回；启动失败返回 code=-1 及非空 stderr。

### Requirement: R10-ancestors — 命名路径一致性
解释器与 Linux native MUST 拒绝沙箱内路径经任何符号链接祖先重定向，包括指向根内目录的链接及写入尚不存在的叶子。直接读写拒绝符号链接叶子；lstat 与删除允许处理链接本身。临时文件前缀不能包含路径分隔符。

#### Scenario: 目录别名和临时文件
- **WHEN** 通过指向当前目录的符号链接访问文件或传入多段临时前缀
- **THEN** 分别返回 SandboxViolation 和 InvalidPath，不新增目标。
