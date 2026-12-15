# 受检单根 ENTRY_V1：首次预链接拒绝、修正与健康进程收据

2026-12-15，Foshan，Windows x64。这里记录**私有入口**而非[早期只取地址的对象检查](object-validation.md)。
实际生成角色、验证对象、链接和启动分开取证。没有打开普通编译、命令行、Hosted、插件或持久缓存路径。

## 输入与边界

- A：`67d22a3404250d9f7903c4cae1bf2611fb9da8c3`，tree `04b437bd34928df15c7e0aa15942e51cf314d556`。
- B：A 的直接子提交 `b8d08a25c3289da3cf7f533d1bfa37ec965f854b`，tree `0c347a28f57746d06203bbe062c8a08a71279ba1`。
  唯一差异是测试专用 `crates/wang-aot/src/linker/coff/checked_fs/closure.rs`（+52）。
- 两次分别在全新输出目录执行一次 `cargo test --locked --offline -j2 -p wang-aot --lib --no-run --message-format=json-render-diagnostics`，
  捕获实际 compiler-artifact 指向的测试映像和同名 .d，核对依赖。不是两次完整 cargo test。
- A 上仅构建一次 ENTRY 与栈对象。MSVC 14.44.35207 Hostx64/x64，runtime.c 实际参数如下（源码路径缩写）：

```text
cl /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_PRIVATE_FS_ROOT_ENTRY_V1=1 /DWANG_FS_ROOT_INPUT_MARKER=wang_fs_root_input_v1_ac2c5cda51e7e9800725659ffc01df70996e7ee4ea4774c05d55d2ae9bea2ee0 <src/runtime.c> /Foentry.obj
ml64 /nologo /c /Fostack.obj <src/chkstk.asm>
```

ENTRY 绑定编译选项及 18 个实际原始输入，Types 绑定六个输入和
`wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`。
Sync、Log 只认独立对象哈希和定义归属，不宣称存在源标记。Log 源和栈汇编相比对照 checkout 有 LF/CRLF
差异，不能把相同 Git blob 当相同原始字节。这里不以旧版 Types/Sync 替代，也没有重生或替换常规 FS 对象。
B 复用 A 实测的五个对象和两份源文件的独立副本，逐件核对前后哈希。实测源文件均 LF：

```toml
[package]
name = "checked"
entry = "main.wang"
```

```wang
async fn report(event: Task) {
    let ok = await event.Join();
    if (ok) { Io.Println(42); } else { Panic("observer"); }
}
fn main() {
    let interval: int32 = 0;
    let target = Task.AfterMs(interval);
    Task.LaunchResumable(report, target);
}
```

## 一次拒绝，保留原始证据

A 上执行的五项是 `checked_root::emit::tests` 的四个 `fs_root_image_` 角色与重定位检查，
加 `linker::coff::checked_fs::tests::fs_root_pair_binds_the_selected_manifest`。5/5，过滤 89；
只证明编译和分类边界，不是任务运行结果。随后单独选择
`linker::coff::checked_fs::tests::fs_root_pair_link_checked_source`（exact、ignored、过滤 93）。
在 `checked_fs/tests.rs:51` 预链接阶段实际拒绝 `disallowed retained support: wang_resume_valid_plan`，退出 101，
**A 未产生 PE**。没有修改或覆盖该收据。

根因是 `runtime.c:54–96` 的纯整数计划校验未完全内联。真实 ENTRY COFF（一基节号）#180 是 .text$mn，
唯一函数符号 #702，static、值 0，另有节元数据 #407；525 B，无出向重定位。函数体 SHA-256
`3C2299CD7B338ACFEC76C9925E4E8414BA807415FF6A262688794725CB2E8A07`。
保留的 REL32 来自 #269 `wk_resume_plan` +0x16 和 #265 `wk_rearm_join_locked` +0x81；
#328 是关联展开信息，#202 的独立 `wk_captured_step` 未保留。B 仅在全输入唯一、ENTRY 私有、零偏移、
独占非空代码节（除节元数据外无别名）、无出向重定位且真正可达时识别该校验函数。
没有将其加为导入、外部提供者或可达性根，没有新增宽泛前缀。

## 修正后的真实链接及单次健康运行

B 只运行原来拒绝的精确链接项：1/1，过滤 93。未重跑五项、CL 或汇编。
新鲜生成的 Wang 对象 SHA-256 `891245AACCE987EF0E2B20E72D078A15799D46C979ABE4D38BAC31DBCB9E8A23`；
有序配对摘要 `3C27C34535EEE07CF2DCF2C6687E8E39F0E0A037CDF2DA1E24398345AFD3B99C`，不是缓存命中。
保留 CODE 2 节及 FS 414 节（91 text、144 pdata、144 xdata、17 bss、2 data、16 rdata）；
初查多出的 34 节 .voltbl 未映射。其余四对象经认证，但此输入不保留它们的节。
映像 64,000 B，PE32+ AMD64，入口 RVA 0x31E0，七节，导入仅 kernel32.dll 的 23 项；
memcpy 是自链接内建而非 DLL 导入。链接收据本身未执行映像。

另开全新空目录，只直接执行一次上述原始 checked.exe，零参数，15 秒硬截止。
stdout 三字节 `34 32 0A`，stderr 空，退出 0。根退出时 Active=1，双 EOF 时 Active=0；
137 ms 双 EOF，138 ms 自然归零，无强制回收，无工作目录残留。输入和 PE 前后未变。

以下各 Job 均在恢复执行前核实独立成员为根进程本身，最终双 EOF、Active=0。
耗时列是观察到根进程退出的时间，不是任务内部计时。
唯一非自然归零的是 A 的 CL：编译器退出 0 后，双 EOF 且等待宽限期后仍有同组 VCTIP.EXE，
核对成员、保留句柄、启动时间、路径和实物哈希后只清理该组的 PID 27240。该行为不是应用成功证据。

| 组 | 项 | PID | 退出 | ms |
|---|---|---:|---:|---:|
| A | Cargo | 77380 | 0 | 90348 |
| A | 五项 | 8880 | 0 | 756 |
| A | CL | 94316 | 0 | 854 |
| A | ml64 | 113372 | 0 | 42 |
| A | 首次链接检查 | 91740 | 101 | 142 |
| B | Cargo | 113616 | 0 | 88591 |
| B | 链接检查 | 66972 | 0 | 799 |
| H | 健康 PE | 36544 | 0 | 131 |

**不能外推**：0 ms 可先终态也可先挂起。没有独立观测双索引、分支顺序、取消、失败、T/F/R/N 账、
工作线程与计时服务各自的 Wait 成功及后续 Close。源码对正常返回要求撤权和结清；
进程输出与 OS 进程组归零不能替代内部证据。没有验证公开默认路由、参数读取、持久缓存、跨平台或通用任务调度。

## SHA-256 索引

A、B、H 是三组互不覆盖的本机收据；未将二进制和收据目录纳入仓库。

| 组 | 文件 | SHA-256 |
|---|---|---|
| A | gate.ps1 | `8EE8D7D7E2777A2EC80C9941E973B2C827630C02B20E466B93FED5340016827E` |
| A | inputs.json | `0F91D425A940ADE6D9CAE7E355D4EF6FA379A6780919A36305DF2B1A601F6BD1` |
| A | started.json | `A9CAEACC9A3867E248F829D5551A80577BE9900AA3FA454DFEB7474013F91F68` |
| A | cargo.json | `48748D15B07F04354FC7E0B82BAFC289C3834EA26499B74DC99870B582210CEF` |
| A | artifact.json | `1987D3F6EBD94485C8AB0F7F0F3897F13F665D03BF8219B7D00F17A89D4947B3` |
| A | artifact.exe | `C785C3E315262DC914B3DD335BD0AD546E68CDC45EA488421EC40676D317BFFE` |
| A | artifact.d | `D3D47BE968FC2B8C1731D152BFE1164CE971449CD10E967D5E210D7ED9D609EB` |
| A | units.json | `8BA2EF38D7A11FFD4D4CF1BC49A0BB5C32761035123EFE496851F71DE7E1DA68` |
| A | units-ok.json | `AFB8DF0D0AD683ED6F23A8610FCA00DB45921F189559E8B465E04844FAC14962` |
| A | cl.json | `4282A9063126DA49244BEA1EB71FE99457520B91EE36CD7AEF5E66C7D221A424` |
| A | asm.json | `FA61726DC210C56223469AE9CD8C6DA2BB13541FB746C31783F4F3A9FFF84F2C` |
| A | link-inputs.json | `619F95F807F768FF00D0A3A9BCA5D23C0F23A3427A9B0A6D8E57665C35CFA80D` |
| A | link.json | `5A2D65422A80A0A86B90E79D02906421C73EE0CB4423070D397ED2867F367C8F` |
| A | link.out | `20B76052FDAF9B3A6191BA6312F7BCCAC98F492F17482E37C0ADB3CE33BB8BCF` |
| B | gate.ps1 | `AF9E700C9C02D24A868CD01C8A4116B519901403269867EE30BFFF2200529CAA` |
| B | inputs.json | `4EA231EE07CD87462F31ECB836A0A5894FCEA4E524407213D8EEA9B55C9AA209` |
| B | started.json | `99C517B753AECED43AAADBAB960E38B5C5A1171F5EBA91BE351049211C556A55` |
| B | cargo.json | `2A7F1A71D3E9034185390EF3DF01419C613C2E2ED62E885477543AB5B72811A1` |
| B | artifact.json | `7B6EE27E956D71B2B8CE1C323529FD85796432396C152F3EF4E42A6B6341F7BB` |
| B | artifact.exe | `34642BF2079CF673ED411864B913A367C28885542E2887F682A9BDEA35916461` |
| B | artifact.d | `F9F9F620631F9B469EF960BEC0511CF9C3F8C3BB187EDC96F25F434015BCFD92` |
| B | link-inputs.json | `155D6C85F7A0F5BF6444B2EE48A567A0F75BEAE932DC219128667348AF1E7C24` |
| B | link.json | `006E03193131B4D45634910703BFCFAD907F1512CD93930392036F2C10F33A53` |
| B | link.out | `C1BBAC752971EBB59EF9B934243D9DCDC8AFB9D0CBEA729BA752480773B5F926` |
| B | link-only.json | `54ECB508FEE13273DD940C51E50EFAD08C33286EB48D6A3CDF80185F6479E3A6` |
| B | pair/input/wang.toml | `3A49EA25B53A818AF99018D81E279E60820EA8EC670902D131C7D81DD2B0FC26` |
| B | pair/input/main.wang | `24EA52CE8E844323696B91F3FD0449519F3CB05AE8750B9C4C2FC5CA001F99D8` |
| B | pair/entry.obj | `F93C2A828C7A92F055C4A4DA8715768579E55C7722C8AAA47441FA4863C9D928` |
| B | pair/stack.obj | `C318B20DC812EAC3CB080060CF86C09A3917ABFC39A86D4FC4594A293244D1AB` |
| B | pair/types.obj | `BC3581C61A49BEB5E027EC2A8F64155B7A9C465377DEB40617A86959C1AC972E` |
| B | pair/sync.obj | `EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942` |
| B | pair/log.obj | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| B | pair/checked.exe | `7A4C6DA7C90ECC92B9722731CFB608885915504CA06679FD9F9AF418C7D1A534` |
| H | gate.ps1 | `0714D398DE8B9FB98F9A92F8A6567D2540349FFEDE825EC213AC980299577658` |
| H | start.json | `F12759E63EDCBDDA74177687A71A27D81B67F39F9451EB62C77299487264CECC` |
| H | admitted.json | `D2E388CBF850BAB385D04B14C379AE5ADB6E161D1FF9F2C1E1FFB3FD59FC218E` |
| H | healthy.out | `084C799CD551DD1D8D5C5F9A5D593B2E931F5E36122EE5C793C1D08A19839CC0` |
| H | healthy.err | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| H | healthy.json | `9D7482F3C18BC4B6F3A26B2624A1E5396DAB9A6251E802647CAA88378E799ECA` |
