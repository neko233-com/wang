## Context

A cold reader reconstructs a virtual graph from source bytes and checked import links. The original physical dependency root is not part of this graph. A numbered folder can also be a real local path.

## Goals / Non-Goals

Retain a moved package's state only for an isolated, unchanged checked tree. Do not establish package authorship, compare Git remotes, certify unreferenced files, change handles, add version tags or generalize cross-package migration.

## Decisions

1. The virtual loader already detects a repeated local import alias. Remember both overwritten and replacing targets on success; do not change ordinary import resolution. The checked graph includes resolved package keys and checked file edges.
2. Compare incoming bindings by checked importer, original key and relative target. Treat a changed or collided folder and its indirect downstream folders as uncertain. Traverse each affected old folder once so a coincidentally unchanged parent path cannot vouch for a moved child.
3. Recover only a single entry edge with a unique key and a single incoming target in each graph, no nested package or cross-folder edges, equal relative paths, checked file edges and raw bytes. Use the matched key and relative path for this swap only. A rejected old key has no candidate equivalent.
4. Keep existing entry, capability and marked-schema checks. An unmatched formerly hot package global fails before initialization; existing nominal type checks reject unresolved class/enum matches. Other owner changes without affected state do not by themselves reject the project.

## Risks / Trade-offs

Even a comment change in a moved helper is a mismatch. First reload unchanged bytes at the new slots, then apply a compatible same-slot edit; otherwise start cold. Ordinary path matching within unchanged bindings is not authentication. This check compares loaded modules only and is not a hot migration contract for shared handle payloads.
