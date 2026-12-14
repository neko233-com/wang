# Foshan Windows x64：RIFF PCM16 片段

基线 `ac5304e21cbf819e65b5132ae22b4c9bc8139373`，仅本包、登记及消费示例。使用合成样本字节，不播放、不访问设备或外部素材。未验整仓、其他平台、引擎、真实音频设备或发布。

- 先以旧 CLI 核对四个改动的 Wang 文件 `format --check`，用相对导入的源码副本检查测试和示例。以本机四个运行时对象、私有缓存、dev 无调试信息和关闭增量执行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`。新 CLI SHA-256 `BA67EEE9DB02A8F738FD722E0B9D761714BC36E4C47E8057D02204E60B1B5901`，已核对内含上述四个对象及 wav.wang 的完整字节。未处理既有编译警告。
- `cargo test --locked --offline -p wang-core --lib -j 2 builtin_packages::tests -- --test-threads=1` 通过 2/2。内置 27→28，Rust 只新增 5 行源码登记。
- `wang check <file> --json` 对库测试和剪辑示例均为 wang-check/1、ok、3 个模块、无诊断。运行 `wang test crates/wang-core/stdlib/tests/wav.test.wang --strict -j 1` 与 `wang test examples/tests.test.wang test_wav_stereo_frames --strict -j 1`，再分别加 `--native`，VM 和 PE 均 8/8 和 1/1。覆盖非零偏移、未知块、空轨、尾部拒绝、对齐、重复块、格式与限额错误、重试、独立输出、完整 32 位字节率和 int32 尺寸上界。上界只做算术检查，不分配大数组。
- `wang run examples/clip_channel.wang`、`wang build-lib examples/clip_channel.wang -o target/wav-evidence/clip_channel.wanglib` 后运行归档、`wang build examples/clip_channel.wang --no-plugins -o target/wav-evidence/pe` 后运行 clip_channel.exe。三者标准输出相同，96 个十六进制字符加 LF。解码后 48 字节，单声道 48000 Hz、两个样本 32767 和 0，SHA-256 `7151276c6afba6ef8ffb7716e1f543774caa65f8ae7c0828f5f4d432432cf20a`。归档 SHA-256 `D9DB42FEEB3703F2640ECAC708B5898219D7D7AA6A5A38131CD1360E316CEC56`，PE SHA-256 `5D3C5EF6EF483276633303147B85F0B1C7CA33C436D90A1A4410F397C77A813A`。检查独立程序 MZ、PE、AMD64 标识。
- 自有进程按句柄追踪，Cargo 各 420 秒期限，包测试及独立参考 VM 各 65 秒，其余 CLI、Python 和 PE 各 40 秒；25 个退出码均为 0，按 PID 和启动时间核对无残留。本次 OpenSpec 严格验证限 exchange-bounded-pcm16-wave 和 stdlib-wav。

## 独立双向参考

将下两段保存为同目录 template.txt 与 reference.py。以 Python 标准库 `wave` 在内存中写入 12 份空轨及不同长度、采样率和声道的样本，加入补零奇长 JUNK 块、data 后的空 note 以及包外哨兵。Wang 在包中检查完整窗口并按绝对偏移重封装。与原始参考字节比较后，以 `struct` 逐字段验证，再以 [wave](https://docs.python.org/3/library/wave.html) 逐帧回读。

运行 `python -I reference.py make`，再 `wang run oracle.wang` 和 `wang build oracle.wang --no-plugins -o oracle-pe` 后运行 oracle.exe。两者标准输出逐字节一致，保存到 oracle.txt，另存示例输出到 clip.txt。执行 `python -I reference.py check`。12 份 WAVE 按输出顺序拼接共 2208 字节，SHA-256 `6d54526d002c054ef2ca57914c9f25e5576ce440fafe89ee7aa665d3a43b3225`。

```wang
import wav;

fn emit(pack: bytes, frames: int32, channels: int32, rate: int32) {
    let meta = wav.inspect_pcm16(pack, 3, pack.Len() - 4, frames, 4);
    Assert(meta.ok);
    AssertEq(meta.pcm_offset, 59);
    AssertEq(meta.channels, channels);
    AssertEq(meta.frames, frames);
    AssertEq(meta.sample_rate, rate);
    AssertEq(meta.pcm_bytes, frames * channels * 2);
    let result = wav.encode_pcm16(pack, meta.pcm_offset, meta.frames, meta.channels, meta.sample_rate, 44 + meta.pcm_bytes);
    Assert(result.ok);
    Io.Println(Crypto.HexEncode(result.data));
}

fn main() {
INPUTS
}
```

```python
from pathlib import Path
import hashlib, io, struct, sys, wave

root = Path(__file__).parent
def make(channels,rate,samples):
    f = io.BytesIO()
    with wave.open(f,"wb") as w:
        w.setparams((channels,2,rate,0,"NONE","not compressed"))
        w.writeframes(samples)
    return f.getvalue()

def verify(raw,channels,rate,samples):
    width = 2*channels
    fields = struct.unpack_from("<4sI4s4sIHHIIHH4sI",raw)
    assert fields == (b"RIFF",len(raw)-8,b"WAVE",b"fmt ",16,1,channels,rate,rate*width,width,16,b"data",len(samples))
    assert raw[44:]==samples
    with wave.open(io.BytesIO(raw),"rb") as w:
        assert w.getnchannels()==channels and w.getsampwidth()==2
        assert w.getframerate()==rate and w.getnframes()==len(samples)//width
        assert w.readframes(w.getnframes()+1)==samples

cases = []
lines = []
for c in (1,2):
    for n,hz in ((0,8000),(1,11025),(2,22050),(3,44100),(17,48000),(257,96000)):
        pcm = b"".join(struct.pack("<h",(i*28573+17)%65536-32768) for i in range(n*c))
        raw = make(c,hz,pcm)
        augmented = raw[:12]+b"JUNK"+struct.pack("<I",3)+b"abc\0"+raw[12:]+b"note"+bytes(4)
        augmented = b"RIFF"+struct.pack("<I",len(augmented)-8)+augmented[8:]
        packed = b"\xa5\0\x55"+augmented+b"\xee"
        lines.append(f'    emit(Crypto.HexDecodeBytes("{packed.hex()}"), {n}, {c}, {hz});')
        cases.append((raw,c,hz,pcm))

if sys.argv[1]=="make":
    src = (root/"template.txt").read_text().replace("INPUTS","\n".join(lines))
    (root/"oracle.wang").write_text(src,encoding="ascii")
elif sys.argv[1]=="check":
    got = (root/"oracle.txt").read_text().splitlines()
    assert len(got)==len(cases)
    for line,(reference,c,hz,pcm) in zip(got,cases):
        raw = bytes.fromhex(line)
        assert raw==reference
        verify(raw,c,hz,pcm)
    clip = bytes.fromhex((root/"clip.txt").read_text())
    verify(clip,1,48000,struct.pack("<hh",32767,0))
    payload = b"".join(bytes.fromhex(line) for line in got)
    print("reference",len(got),len(payload),hashlib.sha256(payload).hexdigest())
    print("clip",len(clip),hashlib.sha256(clip).hexdigest())
else:
    raise ValueError("make or check")
```
