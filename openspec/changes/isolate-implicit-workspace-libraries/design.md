## Context

Wanglib's ordinary default is relative to the invoking process. Native and Web builders already use the project root. Explicit shared outputs already have deterministic slots.

## Goals / Non-Goals

Keep successful workspace libraries independent. Do not change discovery, single-package behavior, archive names or any other target's default.

## Decisions

Preflight only multi-member explicit outputs or native-target library defaults in `workspace_output`. Reuse canonical containment, unique directory mapping and plain-directory checks before invoking member hooks. Explicit paths retain the existing root/hash slot scheme. For an implicit library pass the canonical member's `build` directory to the existing writer; it still selects the archive name and the manifest derives from the returned archive path.

## Risks / Trade-offs

Callers relying on a flat combined folder must follow the member paths or use `-o`. Directory preflight does not provide transactions across members or protect against concurrent changes after planning. The existing per-member error and completion behavior remains in effect after preflight.
