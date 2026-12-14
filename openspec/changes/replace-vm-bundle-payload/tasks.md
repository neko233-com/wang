## 1. Evidence and implementation

- [x] 1.1 Compare direct and reused VM builds on the pinned Windows baseline and measure the retained prior layer.
- [x] 1.2 Reuse checked trailer bounds, copy only the original runtime prefix, and reject incomplete inputs before staging.
- [x] 1.3 Cover exact byte equality, stacked old payloads, marker-like plain data and rejection without replacement. Document the limits.

## 2. Verification

- [x] 2.1 Validate this OpenSpec change and run only the bundle unit group.
- [x] 2.2 Confirm matching bytes and no obsolete source marker with the integrated Windows CLI.
