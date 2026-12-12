# 测试运行器说明

目录模式下，解释器与原生测试共用文件发现逻辑。只收集普通 `*.test.wang` 文件；不沿目录中的符号链接或 Windows 重解析点递归，也不重复执行文件别名。显式传入单文件不受目录过滤影响。

## Native runner 残留进程 / 目录兜底

`wang test --native` 每个测试文件在临时目录 `%TEMP%\wang-native-tests\<label>-<hash>\` 下编译并运行一个独立 PE。上一次运行失败时该目录会被保留以便调试；若旧 `.exe` 仍在运行（例如自旋的 reader worker），它会持有 PE 文件句柄，下一次链接写入同名 exe 时报：

```text
cannot write PE executable ...: 另一个程序正在使用此文件，进程无法访问。 (os error 32)
```

兜底策略（`crates/wang-cli/src/native_test.rs`）：

1. 每个文件构建前，按镜像名 `taskkill /F /IM <stem>.exe` 终止残留进程，再 `remove_dir_all` 清掉旧目录碎屑。
2. 非 `UnsupportedFeature` 的构建失败先视为瞬时文件锁：杀进程、清目录后**重试一次**；第二次仍失败才作为真实构建错误中止。
3. `UnsupportedFeature`（语言能力缺口）不计为重试，直接归类为 `unsupported`。

这只清理本 runner 自己临时目录对应的镜像名，不触碰其它进程。
