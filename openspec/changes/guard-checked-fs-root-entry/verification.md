# Windows x64 MSVC：受检根编译门验收

2026-12-15，实测提交 `ca9c60c071a70adf64dc4b9afd83e61954326491`，树 `f78a6969f143140bc5fc98961fbff20f81437124`。以下均为本次记录，摘要使用 SHA-256。**编译门 5/5；未运行 Wang 程序，未切换任务运行时。** 两项 OpenSpec 校验针对实测提交，在追加本收据和勾选任务之前完成。

## 证明与边界

同一份 Cargo JSON 指定的 `wang_aot` 测试映像，按完整名 `--exact` 分两组运行，`--test-threads=1 --color never`。首组匹配 `checked_root::tests::fs_root_plan_` 下列五项，5 通过、0 失败、81 过滤：

| 名称后缀 | 直接断言 |
| --- | --- |
| `binds_actual_roles_without_switching_runtime` | 核对 `win64-fs-checked-root-compat-v1`、取消位、10 个角色及 await ID。真实内存 COFF 定义 `main`，导入含 `wang_task_after_ms`、`wang_task_spawn_resumable`、`wang_task_drain`，无 `wang_task_run_root*` 导入。 |
| `admits_static_join_and_dropped_waiter_without_magic_values` | 静态 Join、改名、丢弃等待句柄、零延迟；有/无目标取消分别识别 10/8 个角色。 |
| `keeps_wider_valid_images_on_one_compatibility_path` | 取消等待者、静态 Cancel、额外计时器、状态读取和双站不认领；断言分类，不推断其发射或执行结果。 |
| `does_not_claim_explicitly_erased_results` | 等待者或取消结果显式擦除为 `any`，确认真实检查类型并保持不认领。 |
| `rejects_contradictions_before_lookup_and_again_before_codegen` | 检查后启动类型矛盾在编译器构造阶段拒绝；计划的等待角色矛盾在生成前拒绝。不声称实测热缓存命中。 |

另一组 `tests::native_any_class_requires_exact_constructor_keys` 独立 1 通过、0 失败、85 过滤，不计入上述五项，也不是任务生命周期证据。CLI 只构建、核对和封存。本轮没有运行 VM、冷包、生成的用户 PE 或旧私有演示。运行时签发/撤销、取消竞态与迟到、未交 OS 的 Failed、T/F/R/N 归还和未决保管、原子切换及 Hosted/其他平台仍未由本门验收。

## 门禁与产物

同一隔离目标目录、默认配置，清空 `WANG_*`，dev/test 调试信息为 0。先 `cargo test --locked --offline -j2 -p wang-aot --lib --no-run --message-format=json-render-diagnostics`，两组测试后运行 `openspec validate guard-checked-fs-root-entry --strict --no-interactive` 和 `openspec validate coroutines --type spec --strict --no-interactive`，分别输出 `Change 'guard-checked-fs-root-entry' is valid` 和 `Specification 'coroutines' is valid`。再 `cargo build --locked --offline -j2 -p wang-cli --bin wang --message-format=json-render-diagnostics`。两份 compiler-artifact 均为 `fresh=false`。

六个独立 Windows Job 均在执行前核验唯一成员，恢复后根进程 exit 0，双流读到 EOF，最终 Active=0，未强制结束。两个测试 Job 的根退出及 EOF 时各仍计 1，收尾前自然归零，不将根退出当作整组已空。Cargo 上限各 540 秒，其他各 30 秒，仅限验收。

| 记录 | PID | 根退出 ms | Job JSON 摘要 |
| --- | ---: | ---: | --- |
| cargo | 61532 | 95747 | `EA0E80B6889D4278882A82E84C782989BE4C8B1E9D4723A165BB109C40432651` |
| rootplan | 48852 | 860 | `F0570F7EC88668DA7BFA521A5C68E51C0C670344FB53A95C702B10A072EC6551` |
| class | 103852 | 67 | `263B0789C4F8CE1E36C0163629FB224CA939AB7A4454EEB801683163B8398C59` |
| strict-change | 83548 | 569 | `A413C4640CDDEB6A20F6110B9A27DC4F409CE6F222930C53FD0CEBE5C82382AA` |
| strict-spec | 75160 | 545 | `88AE81FBE4068FB4A8519BA56D2C193FAE940568A4A94A6F2293FBD5CAC66C61` |
| cli | 96708 | 40144 | `8DB74DC1EC45751FBCDEE042BD81CA0756AC9F78C40CA114CC2493169EF5C1D4` |

| 实物或索引 | 摘要 |
| --- | --- |
| `wang_aot-5582cceaffcbe411.exe` | `06B10FA9EAB7F65081578E64A75F8371DBDC94954AAA250DB63F289D6D3C7A0C` |
| 同名 `.d` | `75D07AEA4797AEA4C486ECF32614244A1B25F527AD826513B890E9F0E38F000F` |
| `wang.exe`（冻结副本 `candidate-wang.exe`） | `F46868EBDFD69915C574F5E1A3788224E9567EA4E67B07CB122AFBEFD3C6FA94` |
| `wang.d`（冻结副本 `candidate-wang.d`） | `6012792073F90025071737369D83D6110C7AB63E4B03A359154134F76BB0542B` |
| `inputs.json`（源码、工具、预算输入） | `C997B45BCFBD1E06D6DABA0AE0F00DCA22AED92605F9400189958FBAD5D8E91B` |
| `artifact.json`（测试映像） | `575E116AAFE859411550B4BE701A9CA8EF1545773611C56D900C75C4F9B65B41` |
| `passed.json`（两组） | `668AF692DC071BDD4CE5FABE308A0569934281804D1194B615A76D1F1DC80854` |
| `cli-artifact.json`（默认 CLI、对象偏移与各门关联） | `85072036A38F7CEEAB73F8FC2B72FEA22C82034D8A0E81B81048B27166B32439` |

复用同源既有对象，未重新生成；在 CLI 中逐一核对完整对象字节及 `wang_types_input_v1_98a4f1389098bc3d3ab84f0f8208add14ac07cb204690ff2f97cca201bfa4e98`。这是嵌入证据，不是运行证据。

| 对象 | 字节偏移 | 长度 | 摘要 |
| --- | ---: | ---: | --- |
| FS | 24322946 | 146313 | `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183` |
| Log | 24469286 | 52457 | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| Sync | 24521771 | 33165 | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` |
| Types | 24554965 | 374633 | `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56` |
