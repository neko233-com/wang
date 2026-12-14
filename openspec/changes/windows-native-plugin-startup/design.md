## Decisions
复用既有附加宿主尾部格式和 Rust 宿主接口。Windows 胶合只负责取宿主、校验 ABI、传 UTF-8 路径并回收本次临时资源。无尾部只使用可执行文件旁显式宿主；不从调用者目录寻找。

## Boundaries
真实同进程插件替换不代表替换 AOT 机器码，不证明 GUI、移动或 BlackEngine 已迁移。宿主与归档失败必须非零退出，不回到原生 main。
