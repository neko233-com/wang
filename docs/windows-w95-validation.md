# W95 Windows 局部验收

- Foshan / Windows x64 MSVC。基础 `a664be144450bd6d512300037417ed4aa4fbacf7`；受检产品源码 `35f36f6b0a2412731e6a26c0ca251ad1371a7d70`，树 `fd3ea3b2f889b4e1cc2fe6aab8d0281b27605f8e`。补验候选 `5026d3fd4344b8d8bff45001c523ef95dbae2a8e`，树 `68f2faece6354c7a3bab8db167096e72bb08f779`，仅修正两份测试输入，不改变产品源码或对象文件。
- 全局 `ptr` 必须有显式初值，允许 `Ptr.Null()`；拒绝漏写和冷启动时读到未就绪地址。受检同步浮点读、写窗口分别支持 `Load4` 和 `Store4`。不扩展解引用、FFI、通用借用或其他元素类型。

## 实际结果

| 范围 | 证据 |
|---|---|
| 全局指针 | 三项 Rust 定向通过，负例只检查从未运行，良性用例实测为两个真实 `Value::Ptr(0)` 及整型默认 0。源码 VM、无松散源码冷 ABI2 和独立 AMD64 PE 都得到 3 行 12 字节 `278B11A254EAAAA7469D40569ADCD6D0D0E5CFC28AB3836841367FC5390CAA9`。冷包 `D499E97DB61692E6E89EB60053D19F8A8FDD30BD39C958081F880A4F01BD206D` 一份源码、无链接和必需包，独立 PE `EEA75096F91EF3F9D91FB3F986B0DB980C20D52F6C952E53495476764F8303B7` 仅导入 kernel32.dll。五步应用进程全部实测返回 0、双流 EOF、自然归零。应用收据 `C573D6535CCA75A4C5EA759BC6D28275E77813F0FC846D00E1095E97DA07D40B`。 |
| 浮点窗口 Rust | 三项 Rust 定向：范围几何，包括相对/绝对不足和极值；实际 checker 和 ABI2 对活动借用、元素类型、实参类型、Simd 保留和拒绝；实际 AOT IR 核对每次内存读写均在完整边界检查后、使用单次未对齐 F32X4 读或写。原轮范围通过后未重跑；后两项补验收据 `3CA9958A141DCD3EDD88AAF896988FF57865D4043984D3E1D074AB6F4399503F`。 |
| 浮点窗口应用 | 真实默认源码 VM、无松散源码冷 ABI2 和独立 AMD64 PE 都得到 15 行 73 字节 `5D9EAD832CF73ECCB229D7A2936A7152809A1C0BA18126A5D97025609D9D75BD`，核对实参求值次序、四路顺序、规范 NaN、正负零以及窗口外元素不变。冷包 `39D637EE9CD97B9896F2D45BCA05827A9D897C0516E0BF00A25EA47B4B19F259` 只有一份源码、无链接，必需能力顺序为 `Simd, Bytes, List`。不带插件的真实独立原生 PE `5DD7C36503003F2A999B355EE96778FB6645FA76C829FC6693FF7E67BCADAB5E` 仅导入 kernel32.dll。应用五步均返回 0、双流 EOF、自然归零，收据 `9EBAF2F7E46C99ACA5AAE0B9DDBAD502F48B281EF7C65CD6A6597252721B42CB`。 |

## 构建与失败保留

最初编译在检查器缺少 `PackedElement` 的导入时实际返回 101，未生成产品。加入导入后，Core、AOT、CLI 实际重建；编译主进程返回 0 且双流结束，唯一仍在该 Job 的已确认编译器辅助进程另行清理，不称自然归零。随后同路径确认实际自然归零，177 条记录均复用且 CLI 文件、依赖及运行期监视未变。确认收据 `3EEEEEE3B1C4D737A4361701A04A813B64307A5F32B52EE3BDDD018EF573EE6C`；CLI `DD6DFC91C0A1EA12ADB3176F2DCDA0A5689F45CF26825E3C9EDB308ED96E8A28`。

首轮 Rust 浮点夹具用了无支持的 `PackedList.Push`，实际检查拒绝，未执行该 Wang 程序。测试输入改用 `TryPush`，不放宽产品 API。产品真实依赖文件不包含两份补验输入，保留原 CLI 和四项已通过断言，只重编两份受影响的测试产物，并只执行原失败与当时未开始的两项。

Windows 采用本机定向测试，未调用 GitHub Actions；未做 Windows 全量、正式长稳、MSI 安装／回滚或跨平台验收；基础契约的整项勾选仍为 7/25。