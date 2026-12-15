# W93 Windows 局部验收

- Foshan / Windows x64 MSVC，基础 `ebff3576df19177e52d4f1442064f21fec720db2`。受检候选 `92a606bb007f98988b3a0b66840f63067d28505f`，树 `f0b9b9c174490fcd85d1c28425059f0080fada4d`。本批只改变 Win64 x64 自链接路径的正有限 `Math.Log(float64)`，并新增数值夹具。未改变非 Windows、异常输入分支或 `Pow` 使用的私有算法。

## 从失败到修复

在原 W91 CLI 生成的真实 Win64 PE 上，1 下方最近的 binary64 输入返回 `bcb9abca00000000`，绝对值约为数学参考和 VM 结果 `bca0000000000000` 的 **3.21 倍**；第二个下方样本也超出一 ULP。基线实际只做源码、链接、独立 PE 三步，留存收据 `55890CF8801CF56E9F35DDECB836A03A04212A4F2BA6E2B3E11C50C6C88FB4DA`。

Windows Types 仅用一次 `scripts/build-aot-runtime.ps1 -TypesOnly` 在隔离候选构建。验证内容包括当前输入指纹、AMD64 对象和 `wang_math_log` 区段到外部 `log` 的实际重定位；合并候选的六个输入逐字节相同，FS／Sync／Log 三对象未改变。新 Types SHA-256 `F4DFD8E9AD1744132C4EBC422C117AFDCDC22BE436C4E36303BEBB25792F8CFB`，收据 `06FA2F94BF83A3018FF77045A654D6A20B40833013D748975B544A7CCE4609D8`。编译及 CLI 首次构建成功后，各只单独回收同 Job 内经确认的编译辅助进程，不作自然退出。CLI 锁定离线构建；独立暖确认中 177 条产物记录均复用并自然归零，无重编。CLI 确认收据 `D1EAE9BC7E1D16F6DD3B3347D5AD8EF12B58AD15015ACF97615781B9624A5964`。

| 实测范围 | 实际结果 |
|---|---|
| 源码、无松散源码的 ABI2、独立 Win64 | 同一 fixture 在三路均得到相同的 9 行、166 字节，SHA-256 `5090C3AE67FA3CA9DC2DA199281803879639FF7DFC796E5C85BDC10BD4788FEF`。三个贴近 1 的有限用例在本机均为 0 ULP 偏差，门禁允许至多 1 ULP；1、±0、负数、正无穷和 NaN 六个控制位完全匹配预期。 |
| 独立 PE 确认 | 实际 PE 的导入表和 thunk 核实 `msvcrt.dll!log`，仅与 `kernel32.dll` 共同导入；无插件，在空目录直接运行。PE `C2D392D5DFF2032C580D62681CBC70E8360E79128AA28CF4524313328E3AEC15`；冷包 `F532B962A4501C0E01E44D537B6FF429EC654513D86D00FE2C98F210A8AB12DF`。 |
| 进程和范围 | 五个相关 Job 均在运行前纳管、返回 0、双流结束并自然归零，无强制清理。收据 `B21B8553E80388A2BCD6F1CA4966F302FD0DAEA9E15884C875CD66991F779E64`。本批未跑额外 Rust 测试、整仓 OpenSpec、GitHub Actions 或其他平台。 |

本机这九个向量完全一致，不是对任意输入、所有 CRT 或所有平台保证正确舍入。完整基础契约仍 7/25；未进行 Windows 全量、MSI 安装/升级/回滚、正式长稳及跨平台验收。
