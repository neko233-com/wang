## 1. Source scope

- [x] 1.1 Reuse the ordinary Windows VM queue commit gate for ready nonblocking send and receive, retaining all legacy return values.
- [x] 1.2 Add three scoped worker/peer Rust cases and one finite healthy Wang comparator.

## 2. Verification

- [x] 2.1 Measure the three exact `owned_try_channel_` Rust cases: first-growth and spare sends, the three receive entrypoints, and a transfer that commits first.
- [x] 2.2 Verify the one healthy Wang fixture on the exact combined CLI via source, genuinely source-free ABI2 and a stock no-plugins Win64 PE; check real FIFO zero, full-send refusal and eager fallback counts.
- [x] 2.3 Strictly validate this dedicated change; older blocking validation does not count.
- [ ] Validate the canonical coroutines requirement only after its separately reviewed sync.

See the [W77 local evidence](../../../docs/windows-w77-validation.md) for actual scope and receipts.
