## Design

A plan is an ordered list of checked Task join instruction IDs, top-level instruction ordinals and captured target indices, plus an append-only layout of inferred immutable local spills. All target handles are validated before admission; repeated indices are legal. Spill types are scalar or a retained integer Arc cloned from a validated capture. Each stage writes only its newly initialized slots; older data stays owned by the same frame.

The runtime may claim a ready stage only once. Both backends validate the resume PC, Bool delivery and initialized prefix. A successful nonterminal step may return only the immediate checked successor PC; one capacity slot and one pending ticket remain held. A direct cancellation between stages may unlink a dormant frame, reject rearming or stop a queued step at delivery. Exactly the initialized Arc slots and launch-owned references release before the terminal outcome.

This is a bounded sequence, not arbitrary awaits in branch/loop/callback positions. Multi-threaded VM and Win64 MSVC targets are enabled; ordinary calling and unsupported host boundaries are unchanged.
