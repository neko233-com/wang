## Source

- [x] Carry independent binary64 and binary32 values through the internal literal.
- [x] Use the exact checked width in the source VM and ordinary Win64 AOT without changing cast or archive formats.
- [x] Cover exact midpoint neighbors, signed zero and infinity, and pre-artifact E_FLOAT_RANGE.

## Intended local acceptance

- [x] Run the exact `contextual_decimal_literals_round_once_in_vm_and_win64` stock CLI fixture.
- [ ] Validate with `openspec validate round-decimal-literals-directly-to-binary32 --strict` before recording local evidence.
