# W52 验收：全局初始化与布尔 match

Foshan，Windows x64。实测提交 `d9bea6818cabb27ef62ac3f855f42e5d6aae824b`，树 `49fb51f9ba9d4fb44b4f7f4db126d06fe088ad6a`。该树的 W52 文件与 `ce1c6b67e3157f7a05e2138b7685671350586c91` 相同。复用 W51 同一份默认 CLI 和离线构建目录，未重建 CLI。未启用实验选项或外部链接器。

## 实际命令和结果

- `cargo test --locked --offline -j2 --message-format=json -p wang-core --test f2_global_init_order boolean_match_initialization_ -- --test-threads=1`：4 通过，8 过滤。覆盖不可达读取、嵌套及守卫中可达读取的位置、间接调用诊断和全部分支的类型及静态覆盖检查。用本次 Cargo JSON 的全新测试产物和相邻依赖文件确认来源。
- `wang test f2-global-init-match.test.wang --strict -j 1`：1 通过，0 跳过；加 `--native`：1 通过，0 失败，0 不支持。
- 将同一夹具逐字节复制为 `main.wang`。依次运行 `wang run main.wang`、`wang build-lib main.wang -o program.wanglib`、`wang build main.wang --no-plugins -o native`。实际采用默认自链接构建，未运行原提案中的 `build-bin`。
- 核对包内唯一模块与入口源码字节后移走临时 `main.wang`。在仅含归档的独立目录和全新 `WANG_HOME` 中运行 `wang run program.wanglib`（ABI 2），另直接运行清单指定的 `native/main.exe`（bin-aot，PE32+ x64）。源码、冷包、PE 都返回 0，stdout 均为 `7\n11\n22\n31\n1\n`（13 字节，5 个 LF）；末行是有副作用的守卫调用次数。仅冷包 stderr 有一行安装通知。
- `wang format tests/f2-global-init-match.test.wang --check`：1 个文件，0 改动。离线 `openspec validate refine-boolean-match-initialization --strict` 通过。

## 输入和输出 SHA-256

| 文件 | SHA-256 |
| --- | --- |
| `tests/f2-global-init-match.test.wang` 与临时输入 | `070E0A0A4F43B934391C1E3AF4E89AF96DD438251187985C9037777122A30930` |
| 共享 `wang.exe` | `94B335030748D9B485D21996D28A8DC64F3CF89C80B7C9E2FC91E0DCEDCEEBAF` |
| 共享 `wang.d` | `AFA37376A467DEADB9440C89214A68982414ED083A399A8910E5849291AECB22` |
| `f2_global_init_order-6bd39640a456cec3.exe` | `F83D36E0E88454DD9F7E94C591A33D8E9A048AFF7238841A715BDADF77737BE2` |
| 对应 `.d` | `2B3B1419EB92241F1AAF819B964AA063C6EAB07DD4E4F9AF2834A76DED29AAC5` |
| `program.wanglib` | `C021C33689FA887B545A6B4B810EEB9A23E2927C9AD31697AB73FF005C582DA4` |
| `wang.pack.json` | `01B2D78C9E0B449F17DDF14AC108C590E318A550652878342E7BD024AE46E071` |
| `main.exe` | `29B46386E2BEF3B445E82FE29A60230481413A6B2BE0892A86A7DFB992CDCAB2` |
| 三路各自实际 stdout | `64E794A57CAD06ADC999919CB21D19F5A5963033ADA3CC8C92B3AE5F1B0E7E6D` |

## 执行边界

第一次预检因脚本引号拼接错误未通过解析，第二次预检因假定存在 `debug/deps` 停止，各启动 0 个 Job。保留两次记录，改用 Cargo 产物记录后只执行一次。v3 脚本 SHA-256 `2B1B254F97F40CA6A1FA11A545FBCC6DFE658FA68A824D731DEBC4C27341B559`，BeforeExecution 辅助脚本 `154359B928D43E3E02D8182747C8898E5D12F98F7DE32C84689DC01AED27EBEF`。

10 个根进程均先入独立 Job 再恢复，退出码均为 0，标准输出和错误流均达 EOF。9 个 Job 自然归零；Cargo 退出后仍有 1 个经 Job 成员校验的 `vctip`，仅在该 Job 内回收。最终 10 个 Job 均确认退出、Active=0。71 项原始记录清单 `raw.sha256` 的 SHA-256 为 `413BB2E2B7A5EDD396C7A343A697B9AD54AC0BCDE2F2AD7E50A8150F0857F7FD`。这是该 Windows 切片的定向结果，不是全量或跨平台验收。
