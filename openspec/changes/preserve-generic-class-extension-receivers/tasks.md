## 1. Source

- [x] 1.1 Guard the selected implicit receiver using exact checked type identity and the existing inferred-class carrier predicate.
- [x] 1.2 Add two narrow checker tests and the three-module positive fixture.

## 2. Verification pending

- [ ] 2.1 Run the exact two checker tests in `generic_classes`: `inferred_generic_class_cannot_erase_the_implicit_extension_receiver` and `checked_scalar_extension_keeps_distinct_generic_class_receiver_origins`. Do not run the compile-time denial as an application.
- [ ] 2.2 Use one verified ordinary Windows CLI for the same positive fixture in source VM, source-absent ABI 2, and a freshly built Win64 native PE without plugins or incremental caching. Require exact `7\n9\n5\n` stdout in all three modes and a clean exit; keep the normal package installation notice separate from app output.
- [ ] 2.3 Validate this change-local OpenSpec delta and record actual results separately before claiming backend verification.
