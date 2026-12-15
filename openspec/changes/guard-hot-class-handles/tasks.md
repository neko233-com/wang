## 1. Implementation

- [x] 1.1 Require the same physical and paired class identity and unchanged readonly scalar slots.
- [x] 1.2 Check backing and inner alias isolation, index direct owners without retaining them, and keep weak observers weak.
- [x] 1.3 Add one healthy cold/hot comparison and separate declaration and alias checks, and document cold-load boundaries.

## 2. Verification

- [ ] 2.1 Record the focused Windows VM, declaration and alias checks at a pinned source.
- [ ] 2.2 Validate the change and hot-reload-modules strictly.
