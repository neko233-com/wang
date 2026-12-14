## Decisions
- Resolve `@default(member = "Ready")` only during existing bounded default expansion, not during cold construction. The parser stores a bare name and a quoted name as the same annotation value.
- Follow the field's checked enum key in the candidate. The existing checker rejects duplicate names and numeric representations; resolve the exact member in that one regular enum. Never guess from a tag or search by short type name.
- Existing fields never take this route. Their module identity, enum name, active member and encoding must remain compatible. A failure keeps the original program and state available for a retry.

## Non-goals
No implicit enum default, payload synthesis, new class constructor calls, record migration, change to stable-ID declarations, AOT/PE or other-platform claim.
