## Why

VM and Cranelift independently interpreted structural match patterns. Native also repeated integer-to-float conversion on arms already resolved to a float register and could reject a valid match.

## What Changes

- Use a shared executable match plan for ordered arms, guard/result operands, length guards and explicit prefix/suffix index operands.
- Use the checked arm representation, not literal syntax, when adapting a native match result.
- Keep guard laziness, exhaustive coverage and existing syntax. No new patterns or backend.
