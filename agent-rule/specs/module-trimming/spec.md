# module-trimming — 静态可达性裁切（类 C# IL Linker）

> 范围：`wang build --trim` 的可达性闭包、根集合声明、反射安全诊断、产物符号验证。
> 不含：模块开关策略（见 [`../module-gating/spec.md`](../module-gating/spec.md)）、打包格式（见 [`../wanglib-packaging/spec.md`](../wanglib-packaging/spec.md)）。
> 实现：`Build::prune_modules` 接口存在但未接线；AOT 代码剔除 [planned]。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| T1-reachability | 从根出发的调用图/类型/注解闭包 | [planned] |
| T2-roots | `@root`、`[trim] roots`、`@keep` / `@keepmembers` | [planned] |
| T3-reflection-safety | `E_TRIM_REFLECTION` 编译期诊断 | [planned] |
| T4-report | `wang trim report --json` 保留/剔除清单 | [planned] |
| T5-proof | 产物符号与报告一致，`strings` 校验 | [planned] |
| T6-aggressive | 未引用内建（如整个 crypto）一并剔除 | [planned] |

## 约束

- **T3** `--trim` 下 `reflect.new("Name")` 无法静态解析时必须编译期报错并列出候选类型；不得静默返回空对象。
- **T5** 报告声明剔除的符号 MUST NOT 出现在产物字符串表；反之亦然。
- **门禁**：hello 裁切 ≤ 0.15 MB；json+http CLI 裁切 ≤ 2 MB；裁切/不裁切 stdout 逐字节一致。
