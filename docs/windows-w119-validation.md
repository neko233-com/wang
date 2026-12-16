# W119 Windows 局部验收

Foshan / Windows x64 MSVC。基线 `b93e502bb9839c96959e8f210dcb61cae9be94ff`；实测 `6bc7495355cab165370f74f0ae832e2429a3fd77` / `ec951a140023acf2e0c2c4a66a054fdeec3de53b`。

- **纯 Wang JSON Wire：** `decode_string_window` 处理有界字节窗口中的恰好一个带引号 JSON 字符串，严格校验 UTF-8，解码转义控制字符和代理对，按实际解码字节数限额。成功返回独立结果，错误不返回部分数据。既有 DOM 和扫描规则不变。本轮核对 VM，不宣称 native。
- **Windows 验收进程：** 长稳驱动要求宿主具备可靠的挂起启动／恢复，在执行前将进程纳入专属 Job。可选凭据保留已按行读取的标记、完整原始 stdout/stderr、两个物理 EOF、真实退出码和 Job 归零。短夹具的预期退出码 37 原样保留，双流哈希正确，自然归零，不是 Wang 长稳。

## 本机证据

- 单次真实锁定离线 CLI 构建退出 0、双 EOF。根退出后只单独回收同 Job 内唯一已核实的编译器辅助进程，不计自然退出。初次收据包装缺路径变量；从原始构建事件、直接依赖文件及同一真实 CLI 恢复，未重跑。原始 Job `A6CEFB7A96AA1ADD89C5B74E916727F97D0D45F25B616078E4AC0972C5446B86`；收据 `686BE091C84A100913177045C516CA3B805B9E9B7EBBFA4FF951BFD9AB2D040B`；CLI `1BD6C46A5B6DF3E832601F180EC4F203492CBDFBC4425B91E956D252BB06E104`。内嵌完整 JSON Wire 和 Windows FS 字节均与受检源一致。
- 实际 `wang test crates/wang-core/stdlib/tests/jsonwire.test.wang decode_jsonwire_string_ --strict -j 1`：**3/3**，覆盖预算、转义及 Unicode、非法输入拒绝。PID 84380 执行前已纳入 Job，退出 0、双 EOF、空 stderr、自然归零。结果 `F8DD2805C27D7695E4A4C2AC14AE29E9444B6405117EB17CEB2C1521DB0BFD75`。严格 OpenSpec 单项通过 `C2974098200BC5D2BF4D252B5AC1E0C9A724588F777ABDA9059401596088AE32`。已有扫描器实现及用例未被替换，未重复运行旧扫描组。
- Windows 短进程夹具收据 `C6B9652828F5B83D6AF3A55721A45DDD0CA72962AF877DCFCD3A9514229FA13A`：实际 PID 34212、真退出 37、双 EOF、自然归零，无强制清理。

未启动 GitHub Actions，未做整仓回归、实际 72 小时双路长稳、MSI 或其它平台验收。Wang 库工具域估分加 0.12 个百分点；Windows 核心和验收域估分不变，完整基础契约仍为 7/25。
