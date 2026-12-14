## Context

The source checker distinguishes integral and named payload enums. Function signatures serialize their checked types, while the declaration projection unconditionally synthesized an integral enum.

## Goals / Non-Goals

Use the same type identity in both rows, even for two modules defining the same display name. Do not infer the category by reading function signatures; an unused declaration must also be correct. No new JSON keys or changes to source acceptance.

## Decisions

Keep the existing payload predicate private to the checker. Expose only the checked enum's declared Rust type to the CLI; let `Type::key` own category tags and key length. Keep `symbol_id` keyed by declaration kind and qualified name rather than changing it to a type identifier.

## Risks / Trade-offs

Tools that cached incorrect declaration IDs must refresh their project query. These keys are local to a checked graph. The result is not a durable identity or an ABI claim.
