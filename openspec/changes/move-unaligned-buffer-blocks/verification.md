# Windows x64：完整块搬运局部验收

基于 `583be2b6ebf5127ef40154433856a5e3cf9ae85c`。Foshan 本机，使用冻结的 Wave17 CLI（SHA-256 `AF8E12C6D460211BBF8CBDEE8292BF1BD809589596392B406DDBF7797B1567F1`）。没有重编编译器。仅验证 VM、归档、Windows 原生的对应源码路径；内置包重新嵌入须由集成组复核，不代表其他平台、全仓或发布验收。

## 复现条件

在清单外的两个独立目录中分别放基准或候选的 `crates/wang-core/stdlib/binary.wang`，另复制同目录的 `wav.wang`、`png.wang`、`framing.wang`。将三个依赖包、下述测试和示例副本中对应的单名导入换成同目录显式导入，如 `import "binary.wang" as binary;`；不改程序主体。保留 checksum 内置导入。旧 CLI 中的四包已逐字节对照基准。候选与交付源码哈希一致。

| SHA-256 | 基准 | 候选 |
|---|---|---|
| binary.wang | CF491ADB60463781635B061A276E74204E9CAE24B6F55EE974A6085321EDC8F0 | 95E51460B8E2AF036618CB29F3922ADB351DEA8F93AC4EB1E48EC4543A7C48DF |
| 下述 bench.exe | B87370B2F53FA5BBBCE3F29F662DDAA617BAFD0BC83FA05919623B69B37EF4F4 | 4F200985417077EC7E736112D53CAFCCDD19B7E3E1C20C86E04C7D884F312BA2 |

两程序从挂起状态加入各自 Windows Job，经确认后才恢复；同一方式约束全部 CLI 和验证进程，单个最长期限 55 秒。首次试跑一对在进程退出后立即检查 Job 计数时仍见活动项，按句柄清理并核实无残留，这一对不参与计时。只给外层退出计数增加至多两秒的归零等待，**两份 PE 不变**，重新执行完整交错组；51 份已记录的进程回执均为 active=0、status=0，首轮另一个已清理的进程不计入此数。没有按名称清理其他进程。

## 成本

两版用 `wang build bench.wang --no-plugins -o out`，确认 MZ、PE 签名及机器类型 0x8664，计时前核对哈希。每个进程先预热一次，不计进程启动、数据准备和输出，按 `Time.NowUs()` 差值取整组微秒数。各轮前后均不启动编译任务，观察组始末无 Cargo/rustc 活动。大块每次 262144 字节，重叠右移用 262143 字节，WAV 每次编码 65536 帧双声道 PCM16，均 24 次；短字段各 120000 次。每格为旧 / 新。

| 顺序 | 4 B | 15 B | 独立非对齐 | 同缓冲右移 1 字节 | WAV |
|---|---:|---:|---:|---:|---:|
| 旧新 | 5422 / 5109 | 15840 / 16521 | 53063 / 1211 | 51024 / 965 | 53174 / 2185 |
| 新旧 | 6140 / 5099 | 16482 / 15951 | 54653 / 1185 | 61652 / 977 | 54806 / 2228 |
| 旧新 | 5590 / 5161 | 17128 / 16220 | 51927 / 1131 | 54731 / 952 | 54630 / 2303 |
| 新旧 | 4813 / 5214 | 15553 / 17098 | 51140 / 1707 | 54019 / 1115 | 54110 / 2272 |
| 旧新 | 4861 / 5461 | 15509 / 18592 | 50328 / 1338 | 52002 / 999 | 55782 / 2276 |
| 新旧 | 5078 / 5708 | 15615 / 18857 | 52184 / 1211 | 52741 / 954 | 56339 / 2252 |
| 中位数 | 5250 / 5187.5 | 15727.5 / 16809.5 | 52055.5 / 1211 | 53380 / 971 | 54718 / 2262 |

- 短字段不是提速目标。原生 15 B 样本的中位数增加约 6.9%，每次约 9 ns；PE 文件 19456 → 20480 B（增加 1024 B），`.text` 虚拟大小 14592 → 15120 B。启用 `WANG_AOT_MEMSTATS=1`，整个探针分配次数均 404，分配字节 7098936 → 7098872，峰值字节 7094632 → 7094608。不是单函数无分配证明。
- VM 小样本改 size 为 1024，预热参数为 1、32，测量为 2、256。用 `wang run` 交替 4 对，五个中位数（μs）依次为 9281 / 9806.5、20001.5 / 21482、8232.5 / 1044、8302.5 / 1060.5、10022.5 / 3078.5。不要比较两端不同任务量。
- 原生测量行最后两项恒为 619294323、92475649248，VM 小样本为 1512039593、7672618086。数据仅用于判断当前实现取舍，不设自动计时阈值。

```wang
import "binary.wang" as binary;
import "wav.wang" as wav;

fn trial(data: bytes, out: bytes, size: int32, count: int32, tiny: int32) {
    let start = Time.NowUs();
    for i in 0..tiny {
        Assert(binary.copy(out, 1, data, 3, 4));
    }
    let q1 = Time.NowUs();
    for i in 0..tiny {
        Assert(binary.copy(out, 1, data, 3, 15));
    }
    let q2 = Time.NowUs();
    for i in 0..count {
        Assert(binary.copy(out, 1, data, 3, size));
    }
    let q3 = Time.NowUs();
    for i in 0..count {
        Assert(binary.copy(out, 2, out, 1, size - 1));
    }
    let q4 = Time.NowUs();
    var total: int64 = 0;
    for i in 0..count {
        let track = wav.encode_pcm16(data, 3, size / 4, 2, 48000, size + 44);
        Assert(track.ok);
        total += binary.read_be(track.data, size + 40, 4);
    }
    let q5 = Time.NowUs();
    let a = q1 - start;
    let b = q2 - q1;
    let c = q3 - q2;
    let d = q4 - q3;
    let e = q5 - q4;
    let tail = binary.read_be(out, size - 3, 4);
    Io.Println("{a} {b} {c} {d} {e} {tail} {total}");
}

fn main() {
    let size: int32 = 262144;
    let data = Bytes.New(size + 3);
    let out = Bytes.New(size + 1);
    for i in 0..size {
        data[i + 3] = (197 * i + i / 257 * 73 + 29) % 256;
    }
    trial(data, out, size, 1, 1000);
    trial(data, out, size, 24, 120000);
}
```

## 语义与消费者

- 原始修改文件格式、两个测试文件 `wang-check/1` 零诊断。VM、PE 各通过 binary 19/19、wav 8/8。新窗口组覆盖 9 个块边界长度、18 个间距、两个方向，同缓冲与独立缓冲共 648 次复制，按独立逐字节参考比较整个目标；另验短一字节拒绝、重试与跨步幅行方向变化。
- `examples/atlas_png.wang`、`examples/clip_channel.wang`、`examples/stock_delta.wang` 的旧 VM、显式候选 VM、PE 输出完全相同。另用 Python 以原始像素、采样和预期库存文本核对。
- 大样本使用下方 `oracle.wang`。旧、新显式 VM、候选 PE 和 `.wanglib` 的 stdout 逐字节相同。归档逐文件核对本地五个源码模块，另有内置 checksum。将十六进制逐行解码后，Python `zlib` 对原始扫描行独立计算带 CRC 的 PNG（过滤 0、4096 B 存储块、单 IDAT），`wave` 从原始采样独立写入 PCM16，`struct.pack(">I",315)` 拼接原始帧；三者均完全相同。

| 结果 | 长度 | SHA-256 |
|---|---:|---|
| PNG | 5218 | 8f1c6582b2cae57007cb8326e3bb1fc43bdd939f693d46daec02e10542dc71a4 |
| WAV | 5196 | cbf1dc3f0f616943bec15124953b4a46e2deb726aff12a4fc037906ad622ad2d |
| 帧 | 319 | ac2119842edb9379d1a3aff493102199568ac6880ce0646f471e985b7f46e96e |

```wang
import "binary.wang" as binary;
import "wav.wang" as wav;
import "png.wang" as png;
import "framing.wang" as framing;

fn main() {
    let source = Bytes.New(5155);
    for i in 0..5155 {
        source[i] = (139 * i + 69 + i / 233) % 256;
    }
    let image = png.encode_rgba8(source, 3, 257, 5, 1031, 5300);
    Assert(image.ok);
    Io.Println(Crypto.HexEncode(image.data));
    let audio = wav.encode_pcm16(source, 3, 1288, 2, 48000, 5196);
    Assert(audio.ok);
    Io.Println(Crypto.HexEncode(audio.data));
    let payload = source.Slice(1, 316);
    let frame = framing.frame_be(payload);
    let receiver = framing.decoder("be", 315);
    let first = receiver.next(frame.Slice(0, 115), 0);
    Assert(first.ok && !first.ready);
    let second = receiver.next(frame, 115);
    Assert(second.ready);
    AssertEq(second.payload, payload);
    AssertEq(receiver.finish(), "");
    Io.Println(Crypto.HexEncode(frame));
}
```

局部复核：`$w` 为上述 CLI 路径，`$d` 为候选副本目录；使用 pwsh 7，在同等私有进程组和期限下执行。

```powershell
foreach ($f in 'binary','wav') {
    & $w check "$d/$f.test.wang" --json
    & $w test "$d/$f.test.wang" --strict -j 1
    & $w test "$d/$f.test.wang" --strict --native -j 1
}
foreach ($f in 'atlas_png','stock_delta','clip_channel','oracle') {
    & $w run "$d/$f.wang"
    & $w build "$d/$f.wang" --no-plugins -o "$d/consumer"
    & "$d/consumer/$f.exe"
}
& $w build-lib "$d/oracle.wang" -o "$d/oracle.wanglib"
& $w run "$d/oracle.wanglib"
openspec validate move-unaligned-buffer-blocks --strict
openspec validate stdlib-bytes --type spec --strict
```
