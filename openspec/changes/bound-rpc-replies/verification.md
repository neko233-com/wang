# Foshan Windows x64：RPC 回复预算、流边界与关闭

基线 `3fec236517630b87cdb56fbb6095c6b323edfa6a`，仅 server 专项。本轮没有外连、压测、跨平台或整仓验收。

## 控制与候选

- 旧 CLI 中逐字节核对基线 server.wang（SHA-256 `318D457BFEF58FAC2E3AE1E7EC8C835D1909325C860D0A4B2CE5342E0B309AAE`）。原 6 例通过；新加的同客户端别名重复关闭用例失败，第二次 Net.Close 报 `unknown network handle 1`。
- 保留旧 CLI，使用本机隔离缓存、核对四个 Windows 对象；执行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`，关闭增量和 dev 调试信息。新 CLI SHA-256 为 `EBE7344036F53D63EADAF97C3268524BE7F382CDE8972AA7CD44FDB4CFFFE5D1`，核对嵌入完整 server.wang 和四个对象。
- 包源与测试的 `wang format ... --check` 通过，`wang check crates/wang-core/stdlib/tests/server.test.wang --json` 返回 ok、4 个模块、无诊断。
- `wang test crates/wang-core/stdlib/tests/server.test.wang --strict -j 2` 及同命令加 `--native` 各 10/10，无失败、跳过或不支持。新增 4 例，覆盖重复关闭、发送前拒绝后重试、精确上限、0 字节回复、257 字节请求、已关闭优先和另一连接复用同一监听。超限用正常的 4 字节 echo 回复配 3 字节预算，不申请大块响应。

## 独立的正常 EOF 对照

将下列探针保存为 `eof_probe.wang`。每次在本机 `127.0.0.1:0` 新建一个临时回环监听，完整读取此次探针发送的 6 字节正常请求，原样回显起始 2 或 5 个字节，正常结束发送并释放连接和监听。将实际分配的回环地址和下表的参数传入 `wang run eof_probe.wang -- <addr> <case>`，再对照 `wang build eof_probe.wang --no-plugins -o <dir>` 的默认 PE，直接传入相同格式的两个参数。

```wang
import server;
import os;

fn main() {
    let args = os.args();
    let client = server.rpc_client(args.Get(0));
    Net.SetTimeout(client.handle, 3000);
    if (args.Get(1) == "original") {
        client.call(b"ok");
        client.close();
        Panic("expected early EOF");
        return;
    }
    let answer = client.call_limited(b"ok", 2);
    Assert(!answer.ok);
    AssertEq(answer.code, args.Get(1));
    AssertEq(answer.payload.Len(), 0);
    if (args.Get(1) == "truncated_header") {
        AssertEq(answer.length, -1);
    } else {
        AssertEq(answer.length, 2);
    }
    Assert(client.is_closed());
    AssertEq(client.call_limited(b"ok", 2).code, "closed");
    client.close();
    Io.Println(answer.code);
}
```

| 原样回显 | 参数 | VM 与 PE 结果 |
|---|---|---|
| 前 2 字节 | truncated_header | 退出 0，长度 -1、无部分回复、连接已关闭 |
| 前 5 字节 | truncated_reply | 退出 0，声明长度 2、无部分回复、连接已关闭 |
| 前 2 字节 | original | 退出 1，保留 server: truncated response header |
| 前 5 字节 | original | 退出 1，保留 server: truncated response |

所有测试使用本机动态端口，读超时 3000 毫秒，按进程句柄记录退出。Cargo 最长 420 秒，CLI 组及构建各 40 秒，独立探针每次最多 12 秒。复核对应 PID 无残留。`openspec validate bound-rpc-replies --strict` 通过。
