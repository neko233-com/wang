## Decisions

1. Reuse the existing worker identity and scope signal. A candidate operation does not create a child, choose a scheduler, add a wait, or inherit authority from the channel. Entry, unrelated, foreign and unproved callers keep the existing route.
2. Check logical readiness under the channel lock. An authenticated growing send checks its own root close before preparing one spare deque slot. Preparation stays outside the ledger gate. Hold the channel lock so readiness cannot change; take the existing ledger lock immediately before the single push or pop. A declined transfer leaves logical contents alone, even if ordinary reserved backing is already available.
3. Release both locks before any successful transfer notification. A declined transfer neither changes closure state nor notifies. No peek-then-consume, zero sentinel, shadow queue or reverted transfer is introduced.
4. Keep argument evaluation in its existing order. `ReceiveOr` returns the exact already evaluated fallback only if no value was dequeued. A real payload of integer zero remains a received value.

## Evidence boundaries

The focused Rust cases are the ownership evidence: they suspend a real ordinary worker before its queue commit, order its actual root close against that commit and let a distinct peer read the real FIFO. The standalone Wang fixture has no injected close race; it compares healthy scalar semantics through source VM, source-free ABI2 and stock Win64 PE, not equivalent native root-close timing.
