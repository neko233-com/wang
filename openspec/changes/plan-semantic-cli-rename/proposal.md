## Why

Agents need a checked edit plan rather than text search or a GUI action.
The existing editor command only offers a single-buffer local binding query.

## What Changes

Add a read-only CLI rename preview for an ordinary free function and its
checker-resolved direct calls in an explicitly bounded local file-import graph.
Emit exact byte edits, expected bytes and source identity after full in-memory
recheck and a fresh verification of the observed original inputs.

## Non-goals

No apply, workspace scan, package dependency rewrite, method/type/generic
rename, public entry ABI change, disk transaction, or project execution.
