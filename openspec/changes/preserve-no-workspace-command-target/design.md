## Context

Previously `check` and `test` first forced single-project discovery in their workspace fallback, then operated on its root. The separate build fallback did the same. A project root is not necessarily a command target: one package can have many standalone files, and a test subtree need not have a manifest or main.

## Goals / Non-Goals

Preserve the exact requested file or directory when workspace discovery returns no workspace. Keep a real workspace's existing member dispatch, build-output plan, group ownership and diagnostics. Do not change CLI flag compatibility or the upstream discovery algorithms.

## Decisions

Share a single conditional workspace lookup instead of trying to reconstruct the original selection from a discovered manifest. No flag means no workspace search. A missing workspace follows the same code as the ordinary command, including single-project error handling. A selected but empty workspace is still a workspace, and a malformed workspace remains an error.

## Risks / Trade-offs

A script that accidentally relied on the broader package target must now pass the package directory explicitly. Existing archives are not replaced by a failed command. Temp fixtures exercise the CLI handlers in-process; only test group discovery and archive metadata are inspected.
