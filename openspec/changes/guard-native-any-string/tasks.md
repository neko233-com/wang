## 1. Native source boundary

- [x] 1.1 Record the actual native R10 limitation and preserve the runtime-check requirement.
- [x] 1.2 Replace unconditional forwarding with function-local literal identity and a native diagnostic.
- [x] 1.3 Add non-executing lowering refusals and one healthy VM/ABI 2/Win64 consumer.

## 2. Windows verification

- [x] 2.1 Check only the scoped lowering matrix and representative CLI refusal without executing rejected programs.
- [x] 2.2 Compare the healthy consumer in source VM, a source-absent cold archive and a self-linked AMD64 PE; check its format and both scoped specifications.

[Measured results and limits](verification.md)
