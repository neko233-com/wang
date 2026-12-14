## Decisions

- `owner` 必须是以字面量或 `Bytes.New` 初始化且未暴露其身份的局部 Bytes。沿用 take/var 的控制流汇合，独立记录 Bytes 所有权；基础 Len/Get/Set/索引使用不暴露身份。任何取别名、View/传递、存储或导出均失去资格，重新独立初始化可恢复。
- 实参从左到右求值，读取函数名是检查期目标而不是运行值。唯一允许的目标是同模块中无注解的普通同步 `fn(memview) -> int32`；在调用前进行可执行 IR 的具体白名单证明。只能查看传入窗口的 Len/Get/索引和局部整数、布尔值的表达式与控制流，不能访问全局、复制保存窗口、修改字节、调用其他函数、生成任务或越过动态/宿主边界。
- 校验 `0 <= start <= end <= owner.Len` 且长度能由现有 int32 Len 表示；随后才创建描述符或作指针偏移。空的端点有效。Native 使用原 TWangStr 布局及 caller stack slot，无堆描述符，失败不能延长局部生命。VM 用同一 Rc backing 及原 memview 描述符，从不复制负载。
- 不改变普通 memview/SoA；没有对派生 Span、跨任务、FFI 或一般生命周期/耗时上界的承诺。
