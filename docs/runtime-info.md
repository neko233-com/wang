# Runtime 主机信息 API

`Runtime` 命名空间提供无参数的主机环境探测，VM 与 Cranelift AOT 共用同名入口。

| 函数 | 返回 | 说明 |
|---|---|---|
| `Runtime.Version()` | `string` | Wang 语言版本（当前 `1.0.0`）。 |
| `Runtime.Platform()` | `json` | `os`、`arch`、`family`、`endian`、`pointer_bits`、`target`（编译目标三元组，如 `aarch64-apple-darwin`、`x86_64-pc-windows-msvc`）。 |
| `Runtime.Cpu()` | `json` | `arch`、`logical_cores`、`brand`、`features`、`simd_baseline`。 |
| `Runtime.Memory()` | `json` | `total_bytes`、`available_bytes`、`used_bytes`。 |
| `Runtime.Gpus()` | `json` | GPU 数组；Linux 读取 DRM sysfs，macOS 读取 `system_profiler`，优先 `nvidia-smi`。 |
| `Runtime.Disks()` | `json` | 挂载点数组，含 `mount`、`source`、`total_bytes`、`available_bytes`、`used_bytes`。 |
| `Runtime.Info()` | `json` | 汇总 `version`、`language`、`platform`、`cpu`、`memory`、`gpus`、`disks`。 |

示例：

```wang
fn main() {
    Io.Println("Wang " + Runtime.Version());
    Io.Println(Json.Stringify(Runtime.Info()));
}
```

## SIMD 与目标兼容

- x86_64：SSE2 为 x86_64 基线；AVX2 仅在运行时检测到 CPU 特性时启用，并保留 SSE2/标量回退。
- aarch64：NEON 为 AArch64 基线，使用向量水平归约；非 NEON 构建走标量路径。
- AOT C 运行时同样按运行时 CPU 特性派发 AVX2，不要求打包目标机器一定支持 AVX2。
- GPU/磁盘探测失败或受限时返回空数组或 0，不使程序失败；结果在进程内缓存。