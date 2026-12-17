## Why

Agents editing a same-checkout workspace need a fast, deterministic starting point for grouped local tests without paying for CI or claiming that declared dependencies account for every possible runtime effect.

## What changes

Extend existing `workspace-plan` with explicit repeatable changed paths. Emit a versioned read-only affected plan over the admitted declared graph and select the full declared workspace for known configuration changes or declared lifecycle hooks. Older/no-flag invocations remain unchanged.
