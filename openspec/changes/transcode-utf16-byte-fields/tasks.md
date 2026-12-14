## 1. Define the field contract

- [x] 1.1 Check existing packet source, frozen CLI, original VM/cold archive/native output and the UTF-8 scalar rules.
- [x] 1.2 Specify explicit byte orders, absolute failure positions, budget priority and payload preservation.

## 2. Implement and verify

- [x] 2.1 Share the strict scalar reader; add pure Wang two-pass conversion with no per-scalar objects.
- [x] 2.2 Add tests, update the packet example and document the byte-field contract.
- [x] 2.3 Run only the local UTF-8 group, compare strict .NET reference bytes and source/cold/PE outputs, validate scoped specs and record limits.
