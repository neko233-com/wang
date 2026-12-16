## Implementation

- [x] Preflight the exact requested byte-buffer result before cold publication.
- [x] Verify unchanged output, handles and prior code, the same source with explicit discard, and normal scalar output.

## Validation

- [ ] Run the exact Windows `eval_bytes_result` fixture.
- [ ] Validate with `openspec validate preflight-embed-eval-bytes-result --strict`.
