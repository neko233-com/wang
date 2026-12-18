# png：确定性 RGBA8 导出

用 `import png;` 把原始像素导出成独立 PNG 字节。适合图集预览和离线回归对照，不是图片解码器，也不以减小体积为目标。无需安装图像库。

```wang
import png;

fn main() {
    // 两个像素：红色、不透明；蓝色、半透明。
    let pixels = Crypto.HexDecodeBytes("ff0000ff0000ff80");
    let image = png.encode_rgba8(pixels, 0, 2, 1, 8, 1024);
    if (!image.ok) { Panic(image.code); }
    AssertEq(image.data.Len(), png.encoded_len_rgba8(2, 1));
    Io.Println(Crypto.HexEncode(image.data));
}
```

要保存可覆盖的预览文件，另行导入 `fs`，在授权的可写路径上用 `fs.write_byte_buf_atomic("preview.png", image.data);`，不要写十六进制文本。成功提交完整文件后才替换上一版；这不是掉电恢复保证。[图集示例](../examples/atlas_png.wang)直接导出较大缓冲中的 2 × 2 子区域。

## 布局和预算

- `encoded_len_rgba8(width, height) -> int32`：按像素宽高返回完整文件长度。宽高非正或文件超过 2147483647 字节时返回 -1，不需要像素缓冲。
- `encode_rgba8(pixels, offset, width, height, stride, max_bytes) -> Encoded`：pixels 为 `bytes`，其余参数为 `int32`。从左到右、从上到下，每像素按 R、G、B、A 各一字节，传入**未预乘**的颜色值。透明像素的 RGB 原样保留。不做 BGRA 交换、翻转、预乘还原或颜色空间转换。
- offset 是首像素的字节偏移；stride 是相邻两行起点的字节差，至少为 `4 × width`。紧密图像用 offset 0、stride 为行宽字节数。行间填充不参与编码，末行不必补齐。
- max_bytes 包括签名、所有块、过滤字节与完整 zlib 数据，等于结果长度时成功。只限制输出长度，不保证进程有足够内存。不要在编码期间并发修改源数据。

成功时 `ok=true`、`code=""`，`data` 是独立可写字节。失败时 `ok=false`、`data` 为空，按以下顺序给出首个错误。不改动输入，调整参数后可直接重试。

| code | 原因 |
|---|---|
| invalid_limit | 输出上限为负 |
| invalid_dimensions | 宽或高不大于零 |
| too_large | 完整输出无法用 int32 长度表示 |
| invalid_stride | 步幅小于行宽字节数 |
| invalid_window | 负偏移或源缓冲不能覆盖完整像素区域 |
| limit_exceeded | 编码后的完整文件超过调用者预算 |

## 可重现性与成本

每行以过滤类型 0 开头。令 `R = (4 × width + 1) × height`，文件字节数为 `63 + R + 5 × ceil(R / 4096)`。单一 IDAT，zlib 使用固定 4096 字节的 DEFLATE 存储块；不压缩像素，不插入时间、色彩或其他附属块。相同尺寸和可见区域的全部 RGBA 字节决定全部输出，源地址、填充与预算余量不影响结果。

[Wang 源码](../crates/wang-core/stdlib/Png.wang)复用 [binary](binary.md) 和 [checksum](checksum.md)；需要允许这些包及其 Bytes、List、Panic 等能力。模块本身没有文件、网络、GPU、系统时钟、全局初始化或反射根。显式导入才进入模块图。编码线性扫描，除输出外使用固定大小的校验表和计数器，不分配逐行或整图副本。未做实时吞吐或静态无分配承诺。

`png` 是新增内置名，优先于同名清单依赖。原项目如已有名为 png 的外部依赖，需更换依赖键并同步修改 import；本地同名文件用显式路径，如 `import "png.wang" as local_png;`。

[格式依据和设计](../openspec/changes/encode-stored-rgba8-png/design.md) · [Wang 用例](../crates/wang-core/stdlib/tests/Png.test.wang) · [Windows 局部验证](../openspec/changes/encode-stored-rgba8-png/verification.md)

## 检查打包后的图集窗口

`inspect_rgba8_container(data, offset, length, max_bytes, max_pixels) -> Container` 从同一资产缓冲内检查一个完整的 PNG 容器。只接受本库导出的三块布局：`IHDR`（8 位 RGBA、无交错）、一个 `IDAT`、空的 `IEND`；窗口内不得有其它块或尾部字节。窗口外仍可有其它资产。

先检查窗口与输入字节预算，再检查尺寸和声明像素数，最后在可用范围内核对三个块的 CRC-32。不会对 IDAT 解压、检查内部 zlib/过滤器或证明像素有效，也不是通用 PNG 接收器或来源认证。时间随已经通过预算的字节数增长；不复制、修改或保留输入，不分配与图像等大的缓冲区。调用期间不能并发改写输入。

成功后返回宽、高、相对整个 `data` 的 `idat_offset` 及 `idat_bytes`。这些是检查当时的数值，不是借用或以后仍有效的承诺。失败没有部分元数据：宽、高和 IDAT 长度为 0，偏移量为 −1。`byte_limit` 与 `pixel_limit` 也可在同一个原始资产上放宽预算后重试。

[本地图集资产用例](../tests/fixtures/png-inspect-atlas-container.wang)在同一个打包缓冲内检查 2×2 和 1×1，验证紧边界预算以及独立计算的 IDAT 位置。
