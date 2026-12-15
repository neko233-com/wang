## 1. Source

- [x] Use one deliberate Windows share reservation for the existing operation in VM and Win64, with the same non-truncating and held-file checks.
- [x] Leave generic stream and non-Windows behavior, operation IDs and public entry points unchanged.

## 2. Focused Windows evidence

- [ ] One pure lock-path classification unit; no IO from that unit.
- [ ] From one frozen CLI: source VM, archive-only ABI2 and default no-plugin Win64 against private owned markers, plus one dedicated strict check. Run the previously unstarted cases only.
