## 1. Reproduce and specify

- [x] 1.1 Verify that a bad file can be reported as valid and a valid test subtree rejected by the baseline CLI without a workspace.
- [x] 1.2 Pin the no-workspace behavior and workspace/error boundaries in R7 and the project guide.

## 2. Implement and verify

- [x] 2.1 Route all three commands through the original target unless a workspace is discovered.
- [x] 2.2 Cover check, library selection, test group scope, a real workspace and a malformed workspace.
- [x] 2.3 Run the bounded Windows group and validate this change only.
