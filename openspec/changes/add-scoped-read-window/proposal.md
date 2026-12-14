## Why

普通 `memview` 是可写且可保存的别名，不是有期限的只读借用。在两个 Windows 后端，原生 `View().Sub()` 的写会穿透到原始字节，且检查允许返回 view。固定包解析需要保留这一无副本收益，但不能意外保存或修改窗口。

## What Changes

新增 `Bytes.WithReadWindow(owner, start, end, reader)`：同一同步调用内将原始字节的只读范围交给静态核实的同模块读取函数，并只返回 int32。普通检查拒绝逃逸、不可证明的所有者和不安全读取函数。

## Capabilities

### Modified Capabilities

- `language-core`: 作用域校验的只读固定字节窗口。
- `stdlib-bytes`: 新只读用途复用 Bytes/memview ABI，不改变现有 View/Sub/Slice。

## Impact

不引入容器或指针类型。原生窗口描述符为调用方栈临时量、负载不复制；VM 复用原缓冲区，保留现有 Rc 描述符机制。旧有 Pack/SoA 和 mutable memview 路径不变。
