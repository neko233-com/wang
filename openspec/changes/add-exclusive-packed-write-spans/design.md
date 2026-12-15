## Decision

A span is a checker-proven local place. Its identity includes the exact checked owner declaration, lexical declaration and mode. Scope is attached to the current cached executable body; both execution paths require the live identity as well as the checked method, receiver and operands. Ordinary owner/alias methods share one positive permissions rule.

| Live window | Methods on same owner or owner alias | Methods on the window |
|---|---|---|
| None | Existing Len, Capacity, Get, Set, TryPush | None |
| Read | Len, Capacity, Get | Len, Get |
| Write | None | Len, Get, Set |

No second window of that owner is admitted. The only writable operation addresses a relative int32 lane. Start, count, index and value are evaluated in source order once as applicable; backing access happens after operand evaluation. Subtraction-based bounds prevent arithmetic overflow. Live state contains integer geometry and a checked identity, never a lane address. The VM restores lexical state on all block exits; the native compiler restores the enclosing generation context on each lowered block exit. Independent ordinary calls have their own owner activation. Committed edits are not rolled back by a later exit.

## Scope

Do not publish an owned handle, raw bytes, persistent loan, multiloan schedule, cross-call/async loan, generalized element layout, runtime object or encoding change. Win64 code reuses private PackedList backing and existing binary32 value rules. Only these exact paths need later Windows evidence.
