## 1. Contract

- [x] 1.1 Compare the VM tokenizer, path readers and all three native Set passes against R4 and R10.
- [x] 1.2 Specify bracket-only Unicode trimming and preserve bare-key and malformed-fragment behavior.

## 2. Implementation

- [x] 2.1 Reuse the existing trim helper on the bracket token only.
- [x] 2.2 Extend verify_paths and add a room checkpoint with independent expected output and diagnostic selectors. Explain the migration boundary.

## 3. Windows verification

- [ ] 3.1 Pin a matching regenerated Types object, six-source marker, unchanged companion objects and one default CLI.
- [ ] 3.2 Run the focused Wang path tests in VM and strict native; verify the room fixture and both refusals in source VM, source-absent ABI 2 and self-linked Windows x64.
- [ ] 3.3 Check formatting on both Wang files and strict OpenSpec results for only this change and stdlib-serialization. Record measured coverage and exclusions.
