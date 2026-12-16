## 1. Checked cold receiver proof

- [x] Preserve both selection and fallthrough for a guard without a proven value.
- [x] Cover guarded dispatch, cold dependency refusal and unchanged expression effect ordering.
- [ ] Run exact local Rust tests, validate the scoped specification and verify the source fixture on Windows VM and standalone native before claiming parity.
