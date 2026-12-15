# Float32Column 的 Windows x64 VM 存储实测

在 Windows x64 MSVC 的 Wang VM 上，`soa.float32_column(1000000)` 返回的列只有一块行数据缓冲区。有效长度、`Vec<u8>::capacity()` 和分配器收到的数据请求**分别实测为 4,000,000 字节**。三者描述同一块存储，不能相加。构造时只有这一笔请求达到 4,000,000 字节，也是最大的一笔。

## 归属到返回列的分配

[独立探针](../crates/wang-core/tests/float32_column_storage.rs)只在这个测试镜像里把请求原样转交 Rust `System`。它先加载[同一份 Wang 源码](../crates/wang-core/tests/support/float32_column_storage.wang.txt)，用同一 VM 依次构造 5 行和 1,000,000 行。输入参数数组在观测前准备好。每次只记录当前线程的一次同步 `Vm::run_function`，日志预留 32,768 项，溢出、重入导致丢记录或请求失败均不能通过。

| 行数 | 长度 B | 容量 B | 数据请求 B | 固定请求合计 B | 归属到列的存活块 | 窗口内其他存活块 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 20 | 20 | 20 | 310 | 8 | 58 |
| 1,000,000 | 4,000,000 | 4,000,000 | 4,000,000 | 310 | 8 | 0 |

构造返回后，按分配、释放和重新分配重建仍存活的请求。用实际地址与跨度核实每个角色完整落在各自独立的一块内，不能只按尺寸猜测；`Rc` 的值指针可在块内。8 块中 1 块是行数据，另外 7 块合计 310 字节：

| 固定部分 | 块数 | 实际请求 B |
| --- | ---: | ---: |
| `Rc<RefCell<Vec<u8>>>` 所在块 | 1 | 48 |
| `Rc<RefCell<Obj>>` 所在块 | 1 | 96 |
| 两个字段的槽数组 | 1 | 128 |
| 限定键、类型名和两个字段名的字符串缓冲区 | 4 | 38 |

`Vec<u8>` 头在此目标上为 24 字节，已含在 48 字节内。每列的固定成本含本版本的名字和字段表示，不是所有类的布局保证。数据初始全零，三次写入和三次读回覆盖首行、中间行、末行，包括负零；探针核对完整小端字节、其他行仍为零、缓冲区对象身份和数据地址未变。行数据没有逐行装箱，也没有第二份等大的请求。

## 整个解释调用的流量

下表每一行是一次调用，包括解释器临时请求。构造行也包括上面的列本体；不能把调用流量再加到存活块上。释放可以对应窗口之前创建的值。5 行对照先运行，包含首次调用开销，不能据此比较性能或推算单行成本。

| 行数 | 调用 | 分配 | 重新分配 | 释放 | 最大请求 B |
| ---: | --- | ---: | ---: | ---: | ---: |
| 5 | make | 102 | 17 | 37 | 1,216 |
| 5 | write_samples | 659 | 77 | 354 | 7,168 |
| 5 | read_samples | 450 | 40 | 283 | 2,432 |
| 1,000,000 | make | 32 | 4 | 25 | 4,000,000 |
| 1,000,000 | write_samples | 324 | 32 | 325 | 536 |
| 1,000,000 | read_samples | 274 | 23 | 275 | 536 |

这是本次 VM 请求级证据，不是操作系统堆占用、峰值驻留内存、零分配承诺、通用 `List<float32>` 或普通数组的紧密布局，也未测量 Win64 原生后端。

## 复核

- 源提交 `ddb8ff45fc50724240ad9c7881ddd3fac6ec4f15`，树 `5de768db4fad33b5ddfd7032fdf0a302b6d1beaf`。
- 在干净独立目标目录，开发与测试配置的调试信息均设为 0，清除 Wang 环境覆盖。限定此 Windows 测试目标；其他平台因条件编译得到的 0 项不算通过。

```powershell
cargo test --locked --offline -j2 -p wang-core --test float32_column_storage --message-format=json-render-diagnostics -- float32_column_backing_and_headers_are_separate_from_vm_traffic --exact --test-threads=1 --nocapture
```

实跑 1 项、通过 1 项、过滤 0 项。Job 在执行前接管进程，退出码 0，标准输出和错误均到达 EOF，活动进程自然归零。以下为本次本机证据的 SHA-256，不把二进制或日志提交到源码仓：

| 项 | SHA-256 |
| --- | --- |
| `f5-vm-ddb8ff45fc/artifacts.sha256`（16 项） | `111023A3B8D7F0DA1AF42DD81DC9EAD40F52471C7E81B83884C1BAC59FC45035` |
| `sources.txt` | `79BC1F9C11C70FF4FB380CEA810B4C1BF5384D4B08593D9A7A5D8FC5DBDDFACC` |
| `float32_column_storage.rs` | `593FDE7327344521981032B0F09D4023BC859C49199864B3867997FA0B347FC2` |
| `float32_column_storage.wang.txt`（LF） | `622C28182A5959E98FCF97B867B4B7C8E4724F315927EF13D27173BFA1F29F86` |
| `float32_column_storage-2d5b7718c2973af6.exe` | `9F67C26743937E5AC054157A1DEC49A1C1F0DE71F93EB81789DCCDFF179771E4` |
| 同目标 `.d` | `6D9BF8E423446CA79A71D4A9D40D89F47914B6CB72745D7128B94847292FB9BD` |
| `core.out` | `8C0F03F8E4A5109EF88B98AB308B83221061EC06E7A898CB903BC8A0424C4038` |
| `core.err` | `7A312CDB5104774D4BBD06BF627691B36D1770E7C31F6B2AC86E20B8CAF604FC` |
| `rows.txt`（六段流量、两组存储） | `DC766FA5736C70FD433D7B970EEFC71D596CDA39BCBDDA02FF795B83A23713C8` |
