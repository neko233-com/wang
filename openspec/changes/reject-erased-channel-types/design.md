## Context

Type names in Wang carry a checked channel payload contract, but the VM's handle tag cannot prove it once erased. Checking a short object label is not a type witness. Native lowering cannot substitute raw slot identity for a checked downcast either.

## Decisions

- Use a single structural erasure check before ordinary cast/assignment acceptance. It applies to `any` or unresolved generic types and structural destinations containing Channel, including compatible ownership/read-only wrapper coercions whose inner values would otherwise regain a typed channel. Nominal types are not recursively opened.
- Reject with `E_CHANNEL_ERASURE` at the cast expression or the implicit conversion operand. Never perform a round trip or read a channel in rejected cases.
- Preserve exact typed channel identity and one-way erasure. The native representation is unchanged for these two operations; no erased-to-channel native cast is added.
- Keep a VM cast guard as defense in depth, without adding runtime type tags or interfering with proper checker inference for fresh channel construction.

## Non-goals

General erased container/handle type safety, changing channel payload send checks, async channel semantics, or redefining TryReceive's erased return.
