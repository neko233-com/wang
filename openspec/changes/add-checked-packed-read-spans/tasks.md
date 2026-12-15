## 1. Production

- [x] 1.1 Admit a checked lexical read declaration and reject same-owner writes, growth and value escape.
- [x] 1.2 Share range semantics and preserve scope cleanup in VM and Win64 lowering.
- [x] 1.3 Document the supported scope, units and limits.

## 2. Windows verification

- [x] 2.1 Test exact admission and integer ranges in a narrow Rust unit group; rejected Wang programs are check-only.
- [x] 2.2 Compare one healthy source VM, source-free ABI 2 archive and Win64 self-linked consumer; check both scoped specs and fixture format.
