## Why

源码与归档 watch 测试原先先创建进程、再另开两个读线程、最后才设置清理责任。构造途中失败可能没有守卫；普通离域也仅处理根进程，且等待无期限。依赖同一批运行的其他监视器不能被一并结束。

## What changes

Windows x64 两个集成测试共用现有的原生测试进程监管。限于夹具，产品命令不新增超时或终止选项，不改变热重载或调度器。

## Impact

`crates/wang-cli/src/native_test/windows_job.rs` 增加仅测试观察点；`crates/wang-cli/tests/support/watch_process.rs` 接入 `watch_source.rs`、`watch_archive.rs`；契约属于 `testing-runner`。
