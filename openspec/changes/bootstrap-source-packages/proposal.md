## Why
自举编译器尚不能编译真实 binary 包，已有字节路径只是字符串别名，包解析仅识别少量宿主调用。
## What Changes
加入显式源文件映射、可写字节缓冲区、float64 基础运算与独立测试入口。第三代编译器构建解释器、自解析工具以及两个标准库的真实测试程序，验证包源码变更传播。
## Capabilities
### Modified Capabilities
- selfhost-subset: 源码包、字节语义及编译对照。
- aot-wang2cpp: 缓冲消费者在宿主后端的求值顺序与 Unicode 字符位置。
## Impact
涉及 Wang 编写的编译器、宿主两个 AOT 后端及其门禁、文档；不更改宿主类型系统。
