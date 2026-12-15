# 新鲜 VM 核心入口桥：定向验证

受测 Windows x64 MSVC 核心桥尚未接入实际 CLI 命令。它自己创建 `StdHost` 和 VM；按旧路径冷载入一次，才可针对当前同一已检查工程和入口授予归属。不能证明时，在原已载入 VM 上保持原行为。成功继续原等待和退出码；已获归属后的入口错误才有资格关闭该域。不改变 watch、嵌入宿主、重入、原生或默认命令行为。

## 两次实际结果

1. 提交 `99e33e266052f0e9f3a24cc450543d2ceb776744`，树 `e41439e498bdc4e48122aacd8082c2e4c55eb855`。以 `interp::root_cli_bridge::tests::` 筛选：**1 通过、1 失败、184 过滤**。正常源码 37、重检 ABI2 正常返回 0、含一个冷初始化计时器的合法冷包走旧路径并且只载入一次（返回 23）；权限前置诊断仍是 `E_MODULE_DENIED`。另一项已进入新鲜源码入口并返回受控断言错误，但测试期望 span 缺少末尾分号，实际为 `Assert(false);`；该项当次未执行到这个错误的 scoped close 或冷包超时控制。
2. 直接子提交 `a96acbaf66f16eb7ee4ec2163074af98b344922c`，树 `381ae155f974e5d88008d8b361418b65e2a4858a`。只在测试期望中补该分号，没更改产品、源码夹具、严格跨度比较或注记比较。以 `--exact` 只重验下方这一项，**1 通过、0 失败、185 过滤**；上一轮的正常/回退用例没有重新执行。

    cargo test --locked --offline -j2 -p wang-core --lib -- interp::root_cli_bridge::tests::checked_source_and_rebuilt_abi2_preserve_the_first_error_on_scoped_close --exact --test-threads=1

复验中，使用实际受检源码和独立 ABI2 encode/open 重检的两份工程；源码证明不能授权冷包入口。源码侧有界关闭仅返回原始断言诊断。冷包侧维持实际自有计时器退休尾栅栏，以零预算关闭，保留同一首诊断（级别、代码字段、消息、源码对象、含分号的 span 及原调用注记），其后仅追加 `E_ROOT_DRAIN_TIMEOUT`。受控栅栏随后释放，观察到真实服务的 active 从 1 到 0 及票据退休。没有把超时当作静止，也没有对真实命令的用户可见策略、硬实时保证、OS 工作线程终止或重用作结论。

两轮均使用独立目标目录、调试信息 0、无 WANG_* 覆盖、一个受控 Cargo 根、无其他 Cargo 根。都是在执行前纳入自己的 180 秒 Windows Job，实际 stdout/stderr 双 EOF，自然 Active=0，无强制停止。首轮 PID 86892、根 rc 101；复验 PID 14068、根 rc 0。没有执行 CLI、原生程序或其他测试。

## 原始回执

回执根为本机 `.codex/wang-foshan-receipts/`；首轮目录 `w70-fresh-cli-core-99e33e26`，复验为 `w70-fresh-cli-span-a96acbaf`。以下均为 SHA-256，每轮索引还绑定原 argv、构建来源和清理记录。

| 项 | 首轮 | 原失败单例复验 |
|---|---|---|
| sha256.txt | 819F576422FEA81B3923E0CDA6EC9DCAB46F45D14CA1EC7EEADE1114E2B37A5F | C2D53213DE60F0DD4209DD4BB32DAE5DACAA42ED4B583B73D297CA90A3EA9BCE |
| gate.ps1（对应独立 gate 目录） | A8021919944E36E25573FC6CC12ED32EF4B0BB17EED1A68F3E2FA33C31E1BDD7 | D84AE689CB3C2A37AD1FE8F3090F3C4776074E3CDDBB49E6E30B95B3CDFFB36A |
| Cargo 实际单测映像（x64） | 983FDA301CA08907F3BF17D734996A6812DEF5BC2C2FCCFDE1661156728583CD | 1FB46A1D432012F508B9E15D0430308907C6115B9664CBFDB0217990A18CE304 |
| 同次依赖文件 .d | 7201A72EB6C90A7D32C52FD7A061480D9CFBD45F9BAE5DD299F4D1AFC50B43E2 | 84AF87F01F10EEB9CA32F95BB58080BEA8D453E5FC5F89DF4EB973562313FEF2 |
| core.out | 2B5B0D3CAE79FE13DFB53E14B8DD43FEF7D618D7B134A8E723A8E47DB6D99D2A | E4C135DF195D7C77C2440A700491ED42BBA834F9B8E55FEE20EDD489E5E65994 |
| core.err | E0003A6F71572D530C85BBD538CE947C84CC06EA7E47E011EAC078A45611FF54 | 2CEB29F837C64A2FC5C76447C8E666DD47AFB541477BC92494F4B09F222EB402 |
| core.result | 66CCCF998D0E04296C9F761F5F6BD33FF17EA2BB205D614F4E1E138AB9824DAF | D8BA3018DE35A36D74D21B4C68373D3B754C6CD0877D63EE47F6C4195E4E24DC |
| core.cleanup | E82B2CE5A29105484634DEA2003925E5EE2F34666C30DC4A2565B11A383D39BA | 7F8AC74B950F51090BC66AC74BDD214E956872EF68514161C0757D54F5BC99AC |

gate 目录分别为 `w70-fresh-cli-gate-99e33e26` 与 `w70-fresh-cli-span-gate-a96acbaf`。原始回执保留首轮真实失败，未用复验覆盖。
