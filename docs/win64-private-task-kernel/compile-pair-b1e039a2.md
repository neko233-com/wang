# WK1 Win64 双对象私有收据：编译检查完成，作业退出门禁失败

**整组未通过。** 两次独立的编译和对象检查均返回 0，强制未解析边界与真实重定位相符。
辅助进程已退出、输出流已读完，但独占 Job 到 60 秒时仍有一个活动成员。
只在该 Job 上强制清理后确认活动数为 0。未识别该成员，不能判定来源。

## 唯一一次采样

Foshan，源 `b1e039a2bdeb86c2fcfee3d879fc91b080878004`，
树 `7a28a303fc45706253b21cd259f58c76dbba80c7`。沿用
[FS](fs-compile.md) 与 [Hosted](hosted-compile.md) 的原负对照；
公共调用核为 `891139f`，没有整入后续分派。VS 2022 MSVC 14.44.35207
Hostx64/x64，cl 19.44.35228.0、dumpbin 14.44.35228.0，SDK 10.0.26100.0。
两个 C 翻译单元分别使用 `/O2 /TC /c /Brepro /showIncludes`，FS 另有
`/Gy /Gw /GS- /Zl`，Hosted 另有 `/MT`，各自只开启自身夹具宏。
只对新对象做 `/headers /symbols /relocations /directives` 检查，另直接读取 COFF 字节核对。

| 对象 | cl PID / rc | dumpbin PID / rc | 字节 | 节 | 重定位 | 外部 UNDEF | 有类型的数据根 |
|---|---|---|---:|---:|---:|---:|---:|
| FS | 88504 / 0 | 48548 / 0 | 277561 | 1205 | 3663 | 56 | 10/10 |
| Hosted | 5472 / 0 | 44660 / 0 | 165969 | 610 | 2341 | 25 | 11/11 |

四条工具 stderr 均为空。cl stdout 只有输入文件名和 include 轨迹。FS 引入 19 个不同的本树
文件。Hosted 共 257 次、185 个不同路径：本树 14、投影 1、VC 10、SDK 160
（ucrt 22、shared 38、um 100）。本树输入按预登记的 blob 及实盘原始字节核对。
独立的 Hosted 声明投影实际为 207 行、8746 字节，不包含旧终态函数体。
通过了静态布局检查，含 4 字节 LONG 标记与 8 字节地址字的区分；未证明 token 的运行时语义。

## 实际未解析边界

两个对象都是 AMD64。每个预定数据根均有唯一一条 `.rdata` ADDR64，零加数，指向对应已定义的可执行函数。
下表各外部名字只出现为唯一未定义函数，非指令字符串替代；每项都在可执行 `.text$mn` 节有
REL32 实际引用，加数 0。位置为「十进制节号 + 十六进制重定位偏移 : 前一字节」，E8 为 call、E9 为 jmp。

| 对象 | 未定义函数 | 引用位置 |
|---|---|---|
| FS | `wk1_fs_missing_program` | 213+0B:E8 |
| FS | `wk1_compile_requires_wk_run` | 270+78:E8、302+1D:E8 |
| FS | `wk1_compile_requires_wk_deadline_run` | 233+01:E9、264+3D:E8 |
| FS | `wk1_compile_requires_wk_fs_hold_turn_v1` | 268+01:E9、274+2A9:E8 |
| FS | `wk1_compile_requires_wk_fs_hold_batch_v1` | 267+39:E8、274+37E:E8 |
| FS | `wk1_compile_requires_wk_run_with_submit_v2` | 275+177:E8、304+2A:E8 |
| Hosted | `wk1_hosted_requires_fs_resume_unindex` | 3+7D:E8、16+01:E9 |
| Hosted | `wk1_hosted_requires_fs_task_finish` | 4+11:E8、17+01:E9、42+98:E8 |

FS 另有 46 个 Win32 引用和 `__chkstk`、`memcpy`、`memset`、`_fltused`（只有最后一项无重定位），
无默认库指令。Hosted 另有 14 个 SDK 引用、`_errno`、`calloc`、`free`、`_beginthreadex`
和 5 个 GS、映像、TLS 符号；默认库指令为 uuid.lib 两处、LIBCMT、OLDNAMES。
两个对象分别强制保留 V2 分派、Hosted finish 的未解析引用。无应用入口、无对侧执行器导入。
未链接、未运行 Wang 或夹具、未安装对象，未重试；不对 PE 导入、线程运行、业务语义或真实调度器退出作推断。

## Job 与原始证据

独占 Job 模式 `BeforeExecution`，UTC 2026-12-15 01:18:43.9625224 到 01:19:43.986458。
初始 Active=0，挂起的根辅助 PID 112408 在恢复前确认成员关系、Active=1；辅助进程 rc=0。
最后一项 dumpbin 于 01:18:46.2158186 返回，但根进程退出和双流 EOF 不能证明整个 Job 已退出。
记录 `descendant timeout`，限时 60000 ms，清理前 Active=1，调用该独占 Job 的 Stop 后 Active=0、
根进程 exited=true，总用时 60023 ms；外层失败。无成员身份快照，不从已知 PID、工具或文件名推断未知成员。

私有收据目录标识 `wk1-pair-b1e039a2`。主要原件 SHA256：

| 原件 | SHA256 |
|---|---|
| inputs.json | `CD1DE77B71AB4E485ED8D083AE1355EE393DEDF05DA138BC7D685AC98DF863AA` |
| tools.json | `2EC81CF513F72BF6EA6622FF1DBEDCCFFDE12463306F5EACF38CC059B3297DF9` |
| cut/wk1_hosted_projection.inc | `E49AC17CE1583647B217AE555FE937419FBF6FDF92905F154DDDA8764F484B3E` |
| fs.obj | `4D815DEF88C3E5249AEEBA3909953903C8DA45ACBBD74868DB551450E86D7547` |
| hosted.obj | `C72918BB3AB7C31C1C3410D3866651CBEC94BB630B519C64AC444105CA4EE867` |
| fs.cl.stdout | `3A8CF344F4C88524ADDB544B2DCF35901AC1C1B03D4CC290A324083CFA0DE14D` |
| hosted.cl.stdout | `B7709722627A230738480185D6BE3691818CAA56C7A08B391BC03B4F42ABA456` |
| fs.dump.stdout | `FE7DE42CC091B2D3DE5F8FCAC60FF2F3BC697B5BAF035A7EF10D381969C605F2` |
| hosted.dump.stdout | `B200D75AAF137F004CF622305C174FEBB6C9C8CE87880E52F1C371D434C286DE` |
| root.stdout | `7C5F03CD951AF306720A4585BBFB10A631C2B7E2B7E725CD755D9174634285C1` |
| root.stderr（空） | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| job.json | `792DD71D5281B849E51CD8F080FEE09A8B73CE4E9D82229FE4C59B309217102C` |

**仅建议，未实施：** 未来需要新组时，在根进程退出、任一流 EOF、时限到达前，仅通过当次
Job 句柄读取有界的 `JobObjectBasicProcessIdList`。如需识别成员，先用最小查询权限取得句柄，
再用 `IsProcessInJob` 与原 Job 交叉核验后才记录创建时间和映像；退出、权限不足、列表变化
或无法核验时只记未知。不可扫描同名进程、按 PID 清理或扩大处置范围。最终仍只由本 Job
核实 Active 与处理超时，快照不替代退出证据。
