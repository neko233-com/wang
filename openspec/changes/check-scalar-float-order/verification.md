# 默认标量浮点：Windows x64 MSVC 定向验证

2026-12-15，`inferred_float_signs_and_scalar_order_in_vm_cold_and_win64_pe`
首次实际运行通过。只验证默认 Windows 标量路径，不代表严格浮点模式、
所有平台、Hosted、SIMD、并行归约、其他舍入环境或全部数值规则已经验收。

## 执行与身份

- 在 `922246a7da040ab693b3ecbcb8468b9b90c99672` 上用锁定离线
  Cargo `-j 2` 合并编译了 CLI 和两个集成测试。前置
  [归档诊断用例](../render-cold-archive-jsonl/verification.md) 的测试锚
  漏了独立语句的分号，预期结束列 40，实际 41，Cargo 返回 101，
  尚未运行浮点用例。
- 直系修正 `57fe06421d15dd05d4796bc3836d3706d7c4caa2` 仅改归档诊断
  测试的一处语句锚。重新核对 `compiler-artifact` 路径、源与样本、
  `.d` 中的 `CARGO_BIN_EXE_wang` 绑定及原 CLI、原测试文件哈希。
  对上述原编译产物直接执行唯一用例，使用 `--exact`、
  `--nocapture --test-threads=1`。随后只有归档诊断测试重新编译运行，
  Cargo 对同一 CLI 报告 `fresh=true`。
- 浮点用例 PID 75576，603 ms，退出 0；外层 Job 在恢复执行前已纳管，
  根退出瞬间 Active=1，双流 EOF 时自然回到 0。内层 7 个命令均有独立
  20 秒限额及进程回收检查。两次 `openspec validate --strict` 分别验证
  `check-scalar-float-order` 和 `type-system-generics --type spec`，
  PID 48712、44392，均成功、stderr 空、双 EOF 且 Active=0。

## 判定

两次 `check --json` 均退出 1，没有执行拒绝输入。第一份精确检查
四个越界整数字面量和已定型整数混浮点的错误与位置，第二份确认
`@Deterministic` 拒绝浮点签名，错误码 `E_EFFECT_UNPROVEN`。

源码 VM、删除临时源码后的独立单文件 ABI 2 归档 VM、默认自链接
AMD64 PE 均退出 0，应用 stderr 为空，stdout 各为 29 行、279 字节。
各路分别比对测试中独立列出的 28 个 IEEE 位型十进制值及整数结果
`-128`，不是只做后端互比。两个宽度各 14 个结果：左右字面量、
嵌套负号的奇偶性、非零舍入中点、显式整数转换、负无穷及本例
NaN 位型、最小次正规及 0.5/1.5 个次正规单位的舍入、分别舍入的
乘加和两种顺序的三项循环累加。这里的顺序与非融合结论限于所测表达式。

SHA-256：

~~~text
CLI              75F2FB5D6B4D1899CEDABB12D2D82CC46A8FA547F1274959A9F3C81373B3FC9A
test             AC79A27D08BCC71F8D2BF33DC171291969743FDAFCAF2F9B5669632E489CF8D9
test .d          5894C975A2052CE36D13F034635702BF0D803B62D658BB1AC250AB3C004AD3AB
Wang source      A78D6D1712626F43AAC9B1C1C3BB7D5092BC58E1794C0B3F7C70B85252549C07
archive ABI 2    1916DEAE220245CA1F55228F443FC0BBF448829F4E87DE3E48E10EF3F898B875
native image     0ACF4F9A15BD3E7D0EA42540AEF6E0347D22FB5C3910D8608A3DC6011CAABB6C
each stdout      623990F9A5178B0F15FFB3B800D36B677788EF5EDDA67CB17AAA8C3AEB87D561
verified index   03D2BF1C70B449BB9BBA3BCD9331FC5D35F76EFA61703D4E37552D851C981288
~~~
