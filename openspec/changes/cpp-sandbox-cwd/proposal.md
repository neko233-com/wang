## Why
`os.set_cwd` 已有公共 Wang API，生成 C++ 却在运行时抛出未实现。直接调用 chdir 会绕开沙箱并改变相对路径的含义。

## What Changes
抽取文件桥接已有的路径校验，按已解析原语注入，补充受约束的进程工作目录切换。

## Capabilities
### Modified Capabilities
- `stdlib-fs`: 工作目录切换与沙箱根相互独立。

## Impact
C++17 导出、命令行程序与测试子进程；不改 Wang API、VM、Cranelift 或文件能力授权。
