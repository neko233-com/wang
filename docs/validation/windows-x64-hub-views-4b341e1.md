# Windows x64：BlackEngine Hub 无窗口项目视图

本证据仅对应 Wang `4b341e1bccac205846e00034a3321882f3e52a8a`、wang-gui `b8d882450c69df06b65b0e0ed8e1d82435cfb9ae` 和本机 Hub 源码快照。Hub 本机源码没有 Git 元数据；按文件复制并比对 15 个输入的 SHA-256，收据摘要为 `911D02DDF3518B5551E254E8C198C58F3168147429888D0F907DC3FFBA753E82`。这不是 Hub 发布版本。

## 如何复查

1. 在隔离目录创建相邻的 `BlackEngine-Hub` 和 `wang-gui`。Hub 只复制 `wang.toml`、`src/*.wang` 和 `tests/views.test.wang`，逐文件核对。用 `git archive` 从已有 Git 库导出上述 wang-gui 提交；不下载依赖，不复制用户资料或已构建产物。
2. 从隔离的 Hub 工作目录用该提交的 Windows CLI 执行 `wang build-bin tests/views.test.wang --backend native --no-plugins -o <隔离输出目录>`。核对产物是 AMD64 PE，而不是 VM 打包。
3. 用无控制台的独立进程启动探针，唯一参数为新建空目录。仅给该进程将 `LOCALAPPDATA`、`APPDATA`、`USERPROFILE` 指向该目录，捕获两路输出，限定 30 秒。退出 0 且 stdout 精确为 `PASS project filters, sorts, favorites, stale and broken storage`，stderr 为空。重新读入损坏的收藏文件，仍为预期 `broken`。

在 NEKO233 上，默认原生后端从真实 Hub 探针编译了 7 个模块，验证中文搜索、排序、按分类及 GPU 状态筛选、收藏、新旧句柄写入冲突、损坏的收藏文件被拒改。未启动 Hub 图形入口或 Editor，未安装、写真实用户历史、修改 Hub 或运行跨平台测试。窗口创建和实际编辑器交接另验。
