## MODIFIED Requirements

### Requirement: R3-watch-loop-source — `-w` 源码轮询、重装与日志

`wang run -w <src.wang>` MUST 约每 200 ms 比较已发现源码、清单和锁的内容。文件内容变化或已跟踪可选配置的增删须触发重建，只有 mtime 变化不触发。

每次尝试 MUST 重新加载并验证清单和锁，重新解析导入并授权。语法缓存只复用成功且字节相同的解析。只有本轮实际检查输入完全匹配时，MAY 复用同一进程仍存活的检查结果；否则 MUST 重新检查。不以轮询指纹证明缓存命中。

源码基准 MUST 来自实际用于检查的字节，不能用事后采样确认未检查的第二次编辑。通过验证才发布候选，VM 在主入口语句边界尝试安装。失败保留旧程序，成功重新进入 `main`；归档 watch、热状态迁移和持久原生缓存不变。

#### Scenario: 同时间戳的依赖编辑

- **WHEN** 第二个已导入文件的内容改变，但长度和 mtime 保持不变
- **THEN** watcher MUST 重新检查并发布与冷启动行为一致的程序。时间戳单独改变不发布，不以旧 AST 隐藏依赖变化。

#### Scenario: 编译期间又编辑初始或新导入的源码

- **WHEN** 初始构建或一次重建已读取某个源文件，而该文件又在 watcher 记录基准前变化
- **THEN** 下一次内容采样 MUST 将其与实际检查的旧字节比较，不会永久吞掉第二次编辑。

#### Scenario: Save the new ordinary local leaf after an import failed

- **WHEN** a checked local source is edited to import a single-component relative `.wang` leaf beside it in the canonical project, and the actual known path does not exist
- **THEN** the watch attempt MUST report the import error and retain the running program
- **AND** it MUST monitor the resolver-observed leaf for presence, without reading unvalidated source or replaying a discovery pass; a save of that leaf alone MUST retry ordinary validation before publishing a candidate
- **AND** outside paths, package lookups and undiscovered directory contents MUST NOT become presence probes

#### Scenario: 未选中的策略修改

- **WHEN** 只修改未选中的模块 profile，并且已解析的依赖图、源码、生效授权与锁不变
- **THEN** watcher SHALL 复用当前仍存活的已检查程序，照常发布已验证候选并按现有规则保留热状态。

#### Scenario: 已检查输入必须完全一致

- **WHEN** watcher 尝试复用已检查程序
- **THEN** 本轮 MUST 匹配有序模块图、源码字节与来源、导入别名、入口、选中的 profile、生效授权与裁剪集合及各已使用包的锁摘要。无效清单或锁、导入授权失败和语义错误不能用旧缓存掩盖。

#### Scenario: 依赖锁、源码或生效策略改变

- **WHEN** 任何已使用包的锁字节、源码、解析后的导入或生效策略改变，或本轮授权不通过
- **THEN** watcher MUST 重新检查或明确拒绝本轮，不能以旧程序检查结果放过本轮的错误；仍由 VM 原子安装通过验证的候选。

#### Scenario: A newly imported local sibling first saves invalid UTF-8

- **WHEN** an ordinary single-component relative `.wang` source beside its importer is read at its canonical path inside the root package but fails UTF-8 decoding
- **THEN** the watcher MUST retain the checked program and remember a content fingerprint of those exact rejected bytes, without a new syntax or semantic cache entry
- **AND** a repair to that dependency alone MUST trigger the usual checked retry, even when the size and timestamp match or the repair precedes the failed snapshot
- **AND** unchanged rejected bytes MUST NOT cause a retry loop, and this recovery MUST NOT add failed reads from external packages

