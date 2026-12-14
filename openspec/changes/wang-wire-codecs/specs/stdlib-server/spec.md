## ADDED Requirements

### Requirement: S13-wang-wire — Wang 负责帧与参数

server 的公开编解码入口和 RpcClient 的长度读写 MUST 使用 Wang 的 binary / framing，不调用 Sys.ServerFrame、Sys.ServerFrameLen、Sys.ServerPackI64 或 Sys.ServerUnpackI64。保留已有宿主原语供直接调用者使用。客户端发送大帧时 MUST 直接使用原始负载缓冲，先写完整头再写载荷，不能分配第二份等长请求。单连接按请求顺序使用，不承诺并发复用。

#### Scenario: 分开验证裁剪与宿主兼容性
- **WHEN** Windows x64 或 Linux x86_64 musl native 分别构建仅用 server 编解码、直接使用 Sys 帧原语和完整 RPC 的程序
- **THEN** 只有直接调用 Sys 帧原语者保留 wang_frame_codec，只有 RPC 服务使用网络及服务入口；四个公开编解码函数的返回值与既有协议一致。
