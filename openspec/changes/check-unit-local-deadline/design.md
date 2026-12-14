## Context

One private async worker accepts an int32 delay, Channel<int64> and Arc<int64>. It executes a literal print, creates a local Task, awaits it, projects the terminal cause and reports a value. The root joins the activation, never the inner timer. The original control must still be accepted by the legacy path.

## Decisions

1. Mark only the immutable local producer in the candidate shape as provisionally yielding Unit. Keep all other deferred deadlines subject to existing checks. Before publishing checked code, require a complete owner certificate, the same deferred producer ID and a verified failure closure. Missing proof is an error, not a fallback.
2. The start prefix runs once. Keep the resolved signed int32 addition and its exact parameter and zero literal. The local Task cannot be captured, passed, aliased, returned or re-evaluated. Reuse bit 38 of the existing checked plan: no Task argument, one PC, no spill, no successor. The PC1 projection requires the local operand ID and three nominal unit cases. Only Ready projects true. The worker sends the retained payload on true and -1 on false.
3. Check three non-overlapping entry windows over one fresh, capacity-one queue and one owner. Preserve 0, 40 and 60001 as local int32 inputs, the payload 233, exact call arguments, handle identity and left-to-right status checks. The duration is not a literal in the producer. Every Receive follows the corresponding terminal Join. The queue starts empty, has only the checked mutually exclusive writers and one consumer per window, and must be empty before the next start. No intervening alias, Close, prefill, callback or extra use is allowed.
4. A real invalid timer still delivers Failed to the worker. Its false arm reports -1 once, then child failure keeps the joined activation Failed. Admission failure is different: it creates no worker observation. The private receipt check must not wait for an impossible send or invent -1. Only the certified post-Join read may use the nonblocking check, because a valid writer has already finished. Ordinary channel reads retain their existing semantics.
5. Rebuild the lexical windows, IDs, worker and start from the checked body and fresh source lowering. An unrelated or replayed handle cannot acquire authority from an ID or bit alone. Runtime implementations must check actual identity and capture lifetime, and release retained state on terminal or rejected routes. A release is never a terminal case.

## Rollback

Keep the typed dialect off by default. Revert the private checker and corresponding VM/native implementation together. Preserve the existing deadline controls, external observers and ordinary channel handling. Never silently execute an unproved activation synchronously.
