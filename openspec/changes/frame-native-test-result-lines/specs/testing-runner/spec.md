## MODIFIED Requirements

### Requirement: R8-test-groups — 分层测试组与严格执行
测试器 SHALL 用相对文件路径去掉 .test.wang 作为组名，--group 精确匹配组及子树，--list-groups 不执行用例。--strict MUST 拒绝零执行及未支持文件。native MUST 按过滤结果生成入口，按文件限制并发，核对退出码和预期结果，禁止清理其它进程。

#### Scenario: 父组和函数过滤
- **WHEN** 对包含 math/add.test.wang 和 math2/a.test.wang 的目录运行 test 且指定 --group math 与函数子串
- **THEN** 只执行 math 下匹配的用例，串行与并行计数相同。

#### Scenario: 未覆盖文件
- **WHEN** 原生严格运行中某文件不能编译
- **THEN** 诊断标明文件且退出非零，不回退解释器。

#### Scenario: 文件间工作目录隔离
- **WHEN** 解析到 Sys.OsSetCwd 时
- **THEN** 该程序内各用例独占进程工作目录，结束时恢复目录，其他用例执行和项目加载不得并发读到临时目录。

#### Scenario: Native case ends with a partial print
- **WHEN** a native test returns or records a failure after output with no trailing newline
- **THEN** the runtime MUST produce a separate whole status line and the CLI MUST still validate the selected names, order, count and exit status before displaying results
- **AND** displayed output MUST preserve text and intentional blank lines, omit the private boundary and add a newline only to separate an unfinished line from its status
- **AND** complete legacy status lines remain readable; missing, partial, duplicate, out-of-order and unexpected result rows remain errors.
