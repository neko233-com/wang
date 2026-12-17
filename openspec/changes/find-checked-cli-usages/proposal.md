## Why

Agents should be able to inspect the exact affected code before choosing
a replacement name or preparing edits.

## What Changes

Add a read-only Find Usages command for the already-supported ordinary
rename scope. Return the declaration, ordered direct call tokens, and
the exact input identity needed for a later pinned rename plan.

## Non-goals

No edits, replacement choice, arbitrary symbol kind, workspace-wide or
package-external index, dynamic reference inference, or project execution.
