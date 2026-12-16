## Context

The preserving VM load owns old project and global snapshots while evaluating candidate global initializers. Ordinary console dispatch currently skips the existing host/file effect preflight, so irreversible output and input are observable even when the candidate fails.

## Goals / Non-Goals

- Keep console routing and exact text order across stdout and stderr after successful publication.
- Bound pending output and fail before host side effects on rejected candidates.
- Do not claim transactionality for logging, clocks, arbitrary FFI, process effects, or in-flight generations held elsewhere.

## Decisions

One optional buffer belongs to the current hot initialization. Queue at the VM console boundary after rendering each checked print. Before pushing, require both at most 1,024 entries and 1 MiB of UTF-8 payload across both sinks. Empty writes count as entries. Cold and normal calls do not allocate a candidate buffer. The existing canonical builtin admission check denies console input in the provisional phase.

Rollback replaces the previous globals, project, policy and candidate fields, discarding the new output. Commit restores the outer phase, finalizes the installed state/count, drops the replaced VM owners and replays the accepted output exactly once. Replaying through Host is deliberately after this commit and does not introduce a promise to roll back arbitrary host behavior.
