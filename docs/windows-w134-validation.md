# W134 Windows 局部验收

Foshan / Windows x64 MSVC。主线基线 `5ee99a17aa740ac497f954b6fc1d81df8b7e585f`。产品合批 `3781e29dbda132769c5fccd04e6f5ee3e9de7d4e` / `22de920f53c97f7b430c57b2822a68532ff43f36`。

- **Embed 精确 MemView 预检。** 受检 eval 请求返回已知的 MemView 时，在初始化前拒绝；显式不接收结果仍可执行。受检具名 call 保留已有函数、签名、参数及空输出校验优先级，再于执行前拒绝精确 MemView 返回。旧状态、输出槽和宿主回调未受影响；不扩展到 Any、具名 Bytes 或原始 FFI。
- **私有类型化计时交接。** 一帧在 worker、原计时线程和就绪队列间交接，取消与提交有单独仲裁，任务终态不等同于计时线程物理退出。仅在原 Win64 句柄确认退出后 join 并记录异常债务；展开模式的测试不代表发布模式可从 panic 恢复。没有开启公开类型化停驻，宿主保留所有者和原生后端仍须完成。
- **Win64／VM 长稳准备。** 同一候选工作负载及独立离线协议测试，不启动监听、不验证连接／长稳，不能作为正式 72 小时结果。

## 实际本机证据

- 一次真实 Windows 定向编译，收据 `6C1F4A8B7BF96EEF755F0862C6A2E87B4C97E9FAD7AA725118051314028AD70A`，Job `B5376A286BC43CE3CDEE7C3EFC39A70498BBED7EF08CF780DAA109CD93F36D13`；正常 CLI `D583D963569F06E163C2BB8939BA21CE7637BE1105E7B1CD70F02D198C8898EC` 及五个内嵌内容核验。编译器根实际退出 0／双 EOF，已确认的同 Job 辅助另行回收，不计自然。
- 五个定向 Rust 实际 5/5，各运行一次，收据 `C09F51884DC7FB9D59454E4F76EDDA54018508759F518E8B03155CA1AAD06527`；展开模式的实际异常回收测试明确选中 1 项并通过，原计时线程正常退役和 TLS 控制亦通过。均真实退出 0、双 EOF、自然 Active0。
- 精确 Wang 离线协议用例 1/1，收据 `635C9910E899E72FB0915F913BD2A2BCDD7962D88B6CEC56A4D5804BAD1CFC25`，stderr 为空、没有服务输出，真实自然归零；只执行内存协议路径，未启动套接字或长稳。

- OpenSpec 实际严格校验 `preflight-embed-memview-result` 一次通过，收据 `D71D355CC698D98B20ADDAE497103C367ACF75EFB9E97B2CBCA8FB1822138AFB`，实际自然归零、双 EOF。

没有使用 GitHub Actions，未跑整仓、实际 MSI、正式 72 小时或其他平台验收。总估计 79.30%，Windows 核心能力估计 99.98%，完整契约仍 7/25；没有平台正式签收。
