## Why
A versioned writer can legally add a required portable scalar field. V1 import of a save from the previous writer will still reject that missing ID. A Windows host should be able to find this release blocker without allocating a record, changing a live program or probing old player data.

## What Changes
- Expose a directional Rust declaration check and an additive C preflight between already loaded engines.
- Reuse release evolution checks, then require every reader ID to be emitted by that writer. Report declaration failures on the reader only.
- Keep the V1 format, explicit import, hot reload defaults, permissions, statuses and ABI layouts unchanged.

## Impact
Portable record declarations, the embedding header, host documentation and focused Rust/C fixtures. Older libraries may not export the new symbol.
