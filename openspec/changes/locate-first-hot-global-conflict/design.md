## Context

The checked project has a dependency-first initialization plan. Its globals table is a lookup index, not an execution order. Migration used the table, while subsequent ordinary global initialization already used the plan.

## Goals / Non-Goals

Select the first incompatible retained slot deterministically and carry its candidate declaration across the existing error path. Do not reorder the entry, policy or schema checks, alter the migration compatibility rules, collect every error, or make any new concurrency or lifetime guarantees.

## Decisions

Use the existing checked plan, including its cycle and source-order rules, rather than a second independent path or field-name sort. Reuse the checked source and global span for value errors. Keep the standard embedding diagnostic renderer; for a safe-point log append only the available location for this code, replacing control characters in the displayed path. No callbacks or additional VM execution are needed.

## Risks / Trade-offs

The first conflict and the order of successful field-drop notices can change from an unspecified order. If imports are deliberately reordered, the checked first conflict can change as well. Consumers should use the error code and location rather than parse the message as an API. Reverting this isolated change restores the previous unlocated migration rejection; there is no data conversion.
