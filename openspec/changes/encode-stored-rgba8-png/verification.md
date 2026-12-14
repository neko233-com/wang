# Foshan Windows x64：RGBA8 PNG 局部验证

基线 `6f087b426e9869c4c502ad6d49bcd21116dd6ac5`，隔离缓存、MSVC、无新增依赖。只验新增包及其消费者；不代表整库、跨平台或吞吐验收。

## 注册与执行

- 保留原 CLI，以本地运行时对象、dev 无调试信息和关闭增量执行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`。独立候选 SHA-256 `C9DF56224A5BBC7913EDA2D8EFC68A107C0D33FF196174E8813142BE84FB9502`，核对其中包含 png.wang 和四个 Windows 运行时对象。原有编译警告不在本改动范围。
- `cargo test --locked --offline -p wang-core --lib -j 2 builtin_packages::tests -- --test-threads=1`：2/2。内置注册表和目录从 24 增到 25，仅末尾增加 png。不含编解码 Rust 实现。
- 四个变更的 Wang 文件均通过 `wang format <file> --check`。包测试和示例 `wang check <file> --json` 均为 wang-check/1、ok、4 个模块、无诊断。
- `wang test crates/wang-core/stdlib/tests/png.test.wang --strict -j 1` 及加 `--native` 各 6/6。黄金字节由独立 Python 标准库 struct、zlib 生成，不依赖被测包。覆盖透明 RGB、窗口哨兵、可重试预算、零/负/溢出尺寸、短末行及块边界。另跑 `wang test examples/tests.test.wang test_png_atlas_export --strict -j 1` 及加 `--native` 各 1/1，无跳过或不支持。
- `wang run examples/atlas_png.wang`、`wang build-lib examples/atlas_png.wang -o target/png-evidence/atlas.wanglib` 后运行该归档、`wang build examples/atlas_png.wang --no-plugins -o target/png-evidence/pe` 后运行 atlas_png.exe。三者输出与 2 × 2 黄金向量逐字节一致：172 个十六进制字符和 LF。原生文件核对 MZ/PE、AMD64、bin-aot、x86_64-pc-windows-msvc、4 模块，无附加插件。归档 SHA-256 `7410E1A500EC38F287FBB87B86622BDB50B60B0CFAE77F3E69613F77E6D0CA5C`；PE SHA-256 `E528557B909A9082EF775DA866A41E7764B2ECFD583BD51285F43E4A7F4C0CC7`。

## 独立解码对照

另用以下局部输入作 VM 和原生输出对照。以 Python 标准库按大端解析块长、类型与 CRC，要求只有 IHDR/IDAT/IEND 且无尾随字节。对 IDAT 以 zlib.decompressobj 解压到 EOF，核对全部过滤字节和每个源像素，另验 Adler-32、BFINAL、小端 LEN/NLEN 及每块字面值。

```wang
import png;

fn emit(width: int32, height: int32) {
    let stride = width * 4 + 7;
    let size = 3 + height * stride - 7;
    let src = Bytes.New(size);
    for i in 0..size {
        src[i] = (i * 73 + 17) % 256;
    }
    let result = png.encode_rgba8(src, 3, width, height, stride, png.encoded_len_rgba8(width, height));
    if (!result.ok) { Panic(result.code); }
    Io.Println(Crypto.HexEncode(result.data));
}

fn main() {
    emit(2, 455);
    emit(1024, 1);
    emit(2, 456);
    emit(1, 4096);
}
```

| 图像 | 存储块有效字节 | 文件字节 | PNG SHA-256 |
|---|---|---:|---|
| 2 × 2 图集 | 18 | 86 | 3d76a09fa0a0212c2a09f0df652ea54aea6862daef1f9cab84668d638c1037ba |
| 2 × 455 | 4095 | 4163 | e7048f9a6b09ba441259a8c5853e2c5bc0f2eaea660568f4414dddf8744dc84e |
| 1024 × 1 | 4096 + 1 | 4170 | 38c68f9e9412cacaed26f7c49c4d50d9f5845e689fed99b68f50e47568f3ec8d |
| 2 × 456 | 4096 + 8 | 4177 | 503085b7b50fa6bab6de70cb8aed729a89b7d357cd2e3384b4542ce0dbf0d2d7 |
| 1 × 4096 | 5 × 4096 | 20568 | a551a7fab716e89e1ad83547a6f5a39dcb413bb4847eee2403698e19bd73feb8 |

仅对本变更和 stdlib-png 运行 OpenSpec 严格校验。按自有进程句柄等待：Cargo 420 秒，包及跨块探针最多 65 秒，其余 Wang、PE 和独立检查器 40 秒。22 个受控进程日志均退出 0，按 PID 复核无残留。
