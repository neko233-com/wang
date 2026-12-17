## Context

The built-in type-checker expansion already uses ordinary field interpolation for scalar formatting. Native interpolation reads a readonly string as a borrowed field and copies exact byte lengths.

## Goals / Non-Goals

- Keep ordinary field order, exact UTF-8 bytes, empty strings and embedded zero bytes.
- Do not add a new builtin permission, JSON escaping, formatter discovery, normalization, a mutable string slot or VM, archive or hot-update admission.

## Decisions

Allow the existing direct readonly string type in the text-only field allowlist. A matching handwritten method still wins before field validation. The existing formatter reads the field without consuming its storage.

## Risks / Trade-offs

This is display text, not serialization. JSON remains separate until there is non-shadowable checked quoting with proven temporary retirement; ordinary JSON builder calls are not a substitute.
