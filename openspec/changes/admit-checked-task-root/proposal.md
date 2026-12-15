## Why

普通 Win64 自链接已经能在查询缓存前识别局部计时器与单站观察者，但这个分类不能给运行中的程序发权。尤其是主函数显式 Panic，旧入口可以直接终止进程，新入口要先取消自有计时器并允许已登记的观察者收尾。两者可能产生不同的可见输出，不可自动替换。

## What Changes

- 只在 `wang build-bin --no-plugins --checked-task-root` 明确请求时，编译一个 Windows x64 MSVC Console 源码项目。先证明完整图和每个角色，后绑定一组受信的编译器内置对象。任何失败都不给普通路径第二次机会。
- 计时器与单站 Join 共用一个入口、同一代权限和同一套终态账。成功排空、带错排空、未解决保管是三种结果。无额外观测输出。
- 选择由当前版本的源码和链接证明共同约束。现有默认命令、普通 FS、Hosted、测试运行器与 VM 不切换调度。

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `coroutines`: 显式选择单计时器、单观察者的受证原生程序入口和退出。

## Impact

- `wang-cli/src/main.rs` 负责请求校验、单次受检加载和打包报告；`wang-aot/src/checked_root*` 及共享 thunk 负责证明与发射；`linker/coff/checked_fs*`、`build_support/checked_root_assets.rs` 和构建脚本负责封闭配对。
- `runtime.c` 与 `fs_root*` 仅在编译专用对象时互斥选择实际内核，绝不将第二个调度器挂在普通 FS 旁边。未改变 Wang 语法、语言值布局、归档 ABI 或用户可指定的运行时搜索路径。
- 来源门与资产门分离。本改动只提供显式本机选项和配对规约，不分发对象或审签清单。没有独立复核的确切本地配对时，显式请求必须失败；不能把旧观测试验当作当前对象验收。
