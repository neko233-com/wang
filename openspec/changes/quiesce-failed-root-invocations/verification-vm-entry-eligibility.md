# VM 根入口闭合性：定向验证

受测提交 e01445700b0a5636c2fc4f0c1aac5e9893f8dc53，树 35ad031c5134b7d1d7f7534774111375afb4c4c6。本验证只说明后续非 watch 的 Windows 外层入口在哪些情形能取得闭合性证明。现有 VM 入口没有调用此证明，默认不启用归属、取消或失败排空。它不是语言拒绝规则；证明不能成立时，现有已检查程序仍有效。

Windows x64 MSVC，独立空目标目录，调试信息 0，无 WANG_* 开关。只运行一次：

    cargo test --locked --offline -j2 -p wang-core --lib interp::root_eligibility::tests:: -- --test-threads=1

实际 **5 通过、0 失败、0 忽略、176 过滤**。Cargo 根 PID 73480；执行前进入专有 Windows Job，启动时无其他 Cargo 根。实际 exit 0，stdout/stderr 双 EOF，自然 Active=0，未强制停止进程。

- 普通源码与 ABI2 内存包均可用各自重建的已检查工程证明入口。冷包使用普通 encode/open 重检，不执行程序；源码证明不能授权冷载入对象或其函数副本。
- 受检的普通 fallible 入口、真正的续体调用和 PC0 本地计时器路径可以纳入同一个已知主体集合。此处只检查身份和闭合性，不执行 worker、续体或计时器。
- 已知启动函数从受权主体调用可证明，出现在冷初始化（普通 worker 也会重放）则不可证明。未调用的声明或已确定转移之后的分离工作不影响证明；可达的分离工作使这条入口路径不可证明。
- HTTP 重入、宿主调用及未跟踪的查询回调只使私有入口证明不成立；测试仍先用真实 checker 验证这些源文件合法，不打开网络或执行它们。

## 工件

回执目录 vm-root-eligibility-e0144570；索引以真实文件名绑定构建输入、日志和冻结工件。下列均为 SHA-256。

| 项 | SHA-256 |
|---|---|
| sha256.txt | 19AD177703462B1A8D005EC6E80C6EFA9A88914F819FBD32D69202D66339C55C |
| gate.ps1 | 30DE0C53FB105F1D6BD725D9FCC28CD4DE17D87D5558C86B375E841C0398C8A3 |
| Cargo 实际单测映像 | 758FB8783353E07D365BD405B73E3B0EF791A734D1964CE2FEFD4D3EB9DE9B3F |
| 同次依赖文件 .d | C194E9FAE3007D53BF9519FC9BD74CBE5475060F99BB2C3064C6A4CDB745FB49 |
| core.out | ED57702E2D38139CB99F4B90257F36EC741FAC2A4AA217DBE9D00DBAFF3FFA18 |
| core.err | 81C69297130D8E597E372576E1BDF0A13D73368115647C54EE251EF93BC19877 |
| core.result | D0A298E63E75CB51FCB71FE7D7C397ABC8B9CD99FB54C65F6F16542C2A7DCF80 |
| core.cleanup | 76AB61BC8EB0A95D751DF2E4016A50B5460DA6EFE4D1FF4B6C11C8DC37F182B1 |

真实 CLI 入口还须证明新鲜非 watch 的 StdHost 调用、无重入或既有工作，并实现实际根关闭和安全收尾。没有测试 CLI、原生、VM 取消、超时、错误返回或全域静止；不补记其他历史测试。
