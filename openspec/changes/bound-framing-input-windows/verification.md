# Windows x64：固定缓冲的分帧读写

Foshan，基线 `962b9c6a659c1704f39ab7c7c102eff1cc13ffda`。冻结 CLI SHA-256 `3C502879B012F1245C023D41B756CDCF9BDACC452A9B3106CE64894A6F87F826`，逐字节核对其中嵌入的旧 framing 和 binary。旧 framing 为 `FDEACADAA1CB3AF7E1C97E40C555338708A3A11B95B2E21A48BE685A7D5569E5`，新 framing 为 `6724B42C77173AE8EB4E818B956E2C2A8916849AFADFFFF18CCAA601A00D6B39`。只验证本机内存操作，不运行 server、不访问网络，不声称载荷零拷贝或已重建发行 CLI。

## 输入长度与容量

把旧 `framing.wang` 放在以下探针旁边。源码和 Win64 PE 均依次输出 true、5、false、2。旧 `next` 正确地把整个剩余容量当作有效输入；只有两字节有效时，原调用方必须先复制出切片。新接口接受同一个缓冲和有效长度，原接口保持不变。

```wang
import "framing.wang" as framing;

fn main() {
    let buf = Crypto.HexDecodeBytes("044158595a");
    let full = framing.decoder("varint", 4).next(buf, 0);
    let valid = framing.decoder("varint", 4).next(buf.Slice(0, 2), 0);
    Io.Println(full.ready);
    Io.Println(full.next);
    Io.Println(valid.ready);
    Io.Println(valid.next);
}
```

## 局部复验

把候选 `crates/wang-core/stdlib/framing.wang`、`crates/wang-core/stdlib/tests/framing.test.wang`、`examples/stock_delta.wang` 复制到同一个隔离目录，后两个副本只将 `import framing;` 改为 `import "framing.wang" as framing;`。binary 仍使用 CLI 内置的同版源码。集成后可用重建的 CLI 和原始导入直接执行。

```pwsh
wang format framing.wang --check
wang format framing.test.wang --check
wang format stock_delta.wang --check
wang check framing.test.wang --json
wang test framing.test.wang --strict -j 1
wang test framing.test.wang --strict --native -j 1
wang run stock_delta.wang
wang build stock_delta.wang --no-plugins -o out
./out/stock_delta.exe
wang build-lib stock_delta.wang -o stock_delta.wanglib
```

- 三项格式均通过，测试入口的 wang-check/1 为 ok 且没有诊断。VM、Win64 PE 各 14/14，新增 6 项，零跳过、零 unsupported。大小端各 11 个分片点，双字节变长头各位置共 132 个切点；同时检查空窗口、空帧、失败恢复、截断、旧终态和独立载荷。
- 原库存示例与新版（SHA-256 `D8BEBD4E5C142ADCD6004A87116EB672F9724BDC5DACDD04F41744188B48325C`）的源码、冷归档和 PE 六次输出一致：两行 `item=300 change=-150`、`item=42 change=64`（含 LF，39 字节，SHA-256 `FAE5ACC35885F5D843109916DA04F0F8BC58F3AB20C77795649F93ED8CD2FC95`）。
- 冷归档只把单一 `.wanglib` 放进新建目录，从该目录用 `wang run <name>.wanglib` 加载。逐一核对三份源码（入口、framing、binary），不带源码或清单旁车。PE 检查 MZ、PE 和 AMD64 标识。
- 所有 24 次 Wang/PE 启动均在执行前纳入私有 Windows Job，期限不超过 30 秒；每份记录退出码为零、活动进程数为零，按 PID 和启动时间复核无残留。仅本变更和 stdlib-framing 做 OpenSpec strict，无 Cargo、全量、跨平台或远程 CI。

## 重叠和原子性对照

在候选目录保存如下 `oracle.wang`，按上面的命令测试源码、冷归档和 PE。三端输出逐字节相同：462 个返回值和完整目标缓冲，含 50 个空间不足或源区越界拒绝，149630 字节，SHA-256 `ECF595A647DB214017E250435A64EE23D6F489AC544D0E357EECE2F9A8605BEC`。

```wang
import "framing.wang" as framing;

fn one(format: int32, count: int32, dst_offset: int32, src_offset: int32, same: bool) {
    let dst = Bytes.New(160);
    var src = Bytes.New(160);
    var i: int32 = 0;
    while (i < 160) {
        dst[i] = (i * 43 + 13) % 256;
        src[i] = (i * 71 + 19) % 256;
        i += 1;
    }
    if (same) { src = dst; }
    var size: int32 = 0;
    if (format == 0) {
        size = framing.put_frame_le_window(dst, dst_offset, src, src_offset, count);
    } else if (format == 1) {
        size = framing.put_frame_be_window(dst, dst_offset, src, src_offset, count);
    } else {
        size = framing.put_frame_varint_window(dst, dst_offset, src, src_offset, count);
    }
    Io.Println(ToString(size) + ":" + Crypto.HexEncode(dst));
}

fn main() {
    let sizes: [int32] = [0, 1, 4, 15, 16, 17, 31, 127, 128, 129, 155];
    let dst: [int32] = [0, 6, 6, 6, 6, 9, 30];
    let src: [int32] = [0, 6, 7, 8, 10, 30, 9];
    var f: int32 = 0;
    while (f < 3) {
        var i: int32 = 0;
        while (i < sizes.Len()) {
            var j: int32 = 0;
            while (j < src.Len()) {
                one(f, sizes[i], dst[j], src[j], false);
                one(f, sizes[i], dst[j], src[j], true);
                j += 1;
            }
            i += 1;
        }
        f += 1;
    }
}
```

独立参考按不可变的原始字节快照生成结果。此处 varint 仅需覆盖 0 至 155，因此 128 以上的首字节即原数，次字节为 1。PowerShell 7 的 `$expected` 为完整预期输出，包含所有窗口外的哨兵和未覆盖区域。

```pwsh
$expect=[Collections.Generic.List[string]]::new()
$destinations=0,6,6,6,6,9,30
$sources=0,6,7,8,10,30,9
$d0=[byte[]](0..159|ForEach-Object {($_*43+13)%256})
$s0=[byte[]](0..159|ForEach-Object {($_*71+19)%256})
$failed=0
foreach($format in 0,1,2) {
    foreach($length in 0,1,4,15,16,17,31,127,128,129,155) {
        $header=[BitConverter]::GetBytes([int]$length)
        if ([BitConverter]::IsLittleEndian -eq ($format -eq 1)){[Array]::Reverse($header)}
        if ($format -eq 2) {
            $header=[byte[]]@($length)
            if ($length -ge 128){$header=[byte[]]@($length,1)}
        }
        for($j=0;$j -lt $sources.Length;$j++){
            $d=$destinations[$j];$s=$sources[$j]
            foreach($same in $false,$true){
                $dst=$d0.Clone()
                $snapshot=$s0
                if($same){$snapshot=$d0}
                $written=0
                if($s+$length -le 160 -and $d+$length+$header.Length -le 160){
                    [Array]::Copy($header,0,$dst,$d,$header.Length)
                    [Array]::Copy($snapshot,$s,$dst,($d+$header.Length),$length)
                    $written=$header.Length+$length
                } else {$failed++}
                $expect.Add(('{0}:{1}' -f $written,[Convert]::ToHexString($dst).ToLowerInvariant()))
            }
        }
    }
}
$expected=($expect -join [char]10)+[char]10
```
