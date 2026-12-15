# 原生构建迁移：Cranelift

Wang 已删除 wang2cpp、`build-cpp` 和 `--emit-cpp`。没有兼容别名，也不再导出 C++ 源码。已有脚本先按**消费的产物**分类，不要批量替换命令名。

| 需要的产物 | 当前入口 |
|---|---|
| 本机可执行程序 | `wang build examples/hello.wang --no-plugins -o build/hello`；默认与 `--target native` 都强制使用 Cranelift |
| 指定目标的可执行程序 | `wang build-bin <path> --backend native --target <triple> --no-plugins`；需配置[目标工具链](cross-compilation.md) |
| 内嵌解释器的可执行程序 | `wang build-bin <path> --backend vm`，不是原生编译 |
| 供兼容宿主解释执行的源码归档 | `wang build-lib <path> -o build/app.wanglib`，不是目标文件或静态库 |

原生验收须确认 `wang.pack.json` 的 `target` 为 `bin-aot`，运行该目录下的新产物，与 `wang run` 对照输出、退出码及必要的副作用。`build-bin` 默认严格原生；任何原生错误都不会退回 VM。旧 `--backend auto` 调用须改为默认原生、显式 `--backend native` 或显式 `--backend vm`。详见 [Cranelift 支持范围与插件边界](aot-cranelift.md)。

## 显式受证任务入口（Windows x64 MSVC，候选）

这条路径只供本机开发验证。标准源码检出和发行构建不附带这组对象或审签清单。只有在独立 Windows x64 MSVC 检出中，按[本地资产配对规约](../openspec/changes/admit-checked-task-root/release-inputs.md)复核并配对后，自行构建的 `wang` 才能使用它。没有配对时，显式请求报错，默认 `build` 和普通 `build-bin` 不受影响。编译器不会在运行时从源码项目、当前目录或缓存寻找替代对象。

用配对后本机新构建的 `wang` 执行：

```powershell
wang build-bin crates/wang-aot/tests/fixtures/checked_task_root/ready --no-plugins --checked-task-root -o build/checked-ready
```

仅限本机原生 Console（`--mode server`），不接受目标覆盖、VM、插件、增量对象、快速编译、模块裁剪/选择或自定义工具链。若项目在 `[build]` 声明了 `before`、`after` 或 `on_fail`，显式请求会在执行任何 hook 前拒绝，普通构建的 hook 不变。这项检查不是项目沙箱；受检源码加载仍遵循常规依赖解析。编译器要证明一个计时器、同一局部目标和一个只观察一次 Join 的任务。成功后 `wang.pack.json` 的 `retention.checked_task_root` 给出入口 ABI 和链接输入摘要。它不是运行收据。缺少受审包、图形超出范围或对象不匹配都会明确失败；不要运行旧输出。请使用独立输出目录。

**错误行为不同。** 受证主函数在登记观察者后显式 Panic，会保留根错误和非零退出码，并尝试撤销自有计时器、等观察者收尾。与普通立即终止不同，观察者仍可能打印一行。此时两个分支都只能输出整数，不能再触发独立的用户 Panic。取消和到期可竞速，Join 为假也可能是任务失败；不能从布尔值或耗时反推取消是否成功。详见[范围与限制](../openspec/changes/admit-checked-task-root/design.md)。

## Windows x64 桌面可执行文件

在本机 Windows x64 MSVC 上，`wang build-bin src/main.wang --backend native --no-plugins --mode app`
直接链接 GUI 子系统 PE。默认及 `--mode server` 仍为控制台子系统。两者都调用同一个
Wang `main`，只改变链接行为，不额外提供窗口宿主。显式托管 MSVC 路径也直接生成 GUI
子系统；无需在构建后修改 PE 头。其他平台、交叉构建和 VM 包不变。

<a id="consumers"></a>

## BlackEngine 消费边界：正式构建须迁移

**旧源码入口不能用于新的构建。** 仍依赖它的正式消费端尚未迁移；不提供旧工具或兼容开关作为前置。改用公开 Embed ABI 或受支持的原生产物边界，不能把原生可执行文件当成可嵌入的翻译单元。

- Android 的 `tools/pack-apk.wang.ps1` 给生成代码追加平台适配，再用 NDK 构建 `libblackengine.so`。
- iOS 的 `tools/pack-ios.ps1` 和 Windows 的 `tools/windows/build.ps1` 依赖旧源码接口；重载、快照和预算脚本也需改用正式接口。Web 调用方不在当前交付范围。

Windows 已有[真实基础 player 源码的嵌入 ABI 探针及迁移映射](blackengine-windows-embed.md)，没有改动正式 player 脚本，也没有完成发行安装。

迁移后须用真实游戏验证打包、宿主入口、状态读取和重载。现有[移动 VM 方案](mobile-hot-update.md)并未替这些脚本完成迁移。Wang 离线 Playground APK 使用 WebView + Wasm，不能作为 BlackEngine 的验证证据。
