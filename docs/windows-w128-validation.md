# W128 Windows 局部验收

Foshan / Windows x64 MSVC。基线 `767a8163040acf3cb26e99ed795f2ae0add7bd2e`；实际候选 `cd74aa533557412edf4b6db4e567fd750a80c61d` / `ace50daf0eb58bf617adce416f9b5d9e376a791d`。

- **受检任务整数除法。** 已证明是同类型、有闭合操作数的有符号或无符号 64 位整除／取余，走既有失败清理和终态路径。操作数按顺序求值；零除后不求后续参数，清理后才发布 Failed。不把这一证明当成一般任务或其它数值模式支持。
- **嵌套 Option。** 现有标量 Option 布局可传给受检、全部为空的内层匹配，不覆盖已经具体定型的值或冲突布局；守卫和被选结果的原顺序不变。
- **初始化阶段分析。** 一次性 `wang analysis --json` 在实际受检初始化失败后，仍返回一条完整错误文档并以非零退出。保留已产生的标准输出和已完成函数画像，不运行 main。普通解析、检查和预检错误及在线服务的行为不改。

## 实际本机证据

- 原始离线锁定构建 `662BCEAD92AC608E93CBFDAF9428FA015C28930767126DA0E0D0A5878888AEEF`，正常 CLI `F29E229EA517B4772596F57FC3414149EB98522E5CD4747717C39A5F801FBDC7`，验真四块内嵌运行时及 Wang 标准库对象；实际退出 0、双 EOF，确认的同 Job 编译器辅助进程单独回收。
- 三项精确定向 Rust 通过，收据 `BD680469CE087E24686BB841618C7638854BDF1CB0439C7E7DF356D8B6D2FC94`，实际进程双 EOF、自然归零。
- 任务与嵌套 Option 两组源码 VM／无插件 Win64 构建／源文件移除后的独立 PE 实际通过。任务两端 17 行 stdout 相同、两条预期零除 stderr 均保留，失败前没有打印后续实参；收据 `B519B0D1DC34F7B39C1212E8E68C9DFA1CAF858199D4207F484E1B893D555C52`。嵌套 Option 两端 8 行 stdout 相同、stderr 为空，收据 `FC59572CF4D6F96E66F69F7A75A32C31C1B1AFC0DF3358DE2842A3F142DD5BE7`。
- 实际分析 CLI 失败例退出 1，仅一条 JSON 错误文档、保留旧 marker、两条已完成调用记录及定位，未进入 main；收据 `944C9E5B56B38C95ADB8A2182DBAC9AD40E2F3327CCAD1B9DEF379F8D1A6AD47`。成功例退出 0，保留 marker 和 main 输出、三条调用记录，收据 `8385B0F5532D76A0645BAFB6C3110A81D952C642551574B61D0EAF3EB32CD1C0`。八个实际产品进程均双 EOF、自然归零；未复跑同一 CLI 集成包装。
- 三项严格规范通过：任务除法 `2C03A245F901F16CC43D221AF9CDAB648C3C91C222971C0D7CFAD0F7065A71FA`；Option `9FCD3140D356333C7547589B64B5A8448DBC7B4F4D36EEA30F4F40F6AE4CD056`；初始化分析 `D977C01E7B3C44046D182330A36EFDEB4765377CDE234A7B3ABAAEC3DDAE2255`。

未使用 GitHub Actions，未执行整仓、正式 72 小时、独立 MSI 或其它平台验收。完整基础契约 7/25。
