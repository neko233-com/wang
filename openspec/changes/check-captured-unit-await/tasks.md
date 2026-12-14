## 1. Checker and IR

- [x] 1.1 Agree the captured target, Unit terminal shape and shared verification interface with both backends.
- [x] 1.2 Implement lexical result provenance, the one-site proof and a dedicated Unit operation.
- [x] 1.3 Add the migrated race, verify that only the launch and wait expressions changed, and add focused positive and negative checker tests.

## 2. Joint evidence required

- [x] 2.1 Verify the checker groups with and without the isolated capability, including retained int32 and explicit-launch controls.
- [x] 2.2 Validate the migrated 100-round race on Windows VM, rebuilt cold archive and default Win64 PE, with the original Arc, completion and delivery assertions.
- [ ] 2.3 Verify distinct terminal outcomes, invalid dependency rejection, cancellation, resource cleanup and scope drain. These checks alone do not authorize switching the default.
