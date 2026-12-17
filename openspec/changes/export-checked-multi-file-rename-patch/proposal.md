## Why

Agents can already plan a checked cross-file rename as JSON, but a unified
diff handoff currently refuses when edits touch more than one file.

## What Changes

Add explicit `--multi-file` to `wang refactor rename-patch`. Produce one
bounded diff for the same checked local package and snapshot. Leave the
default single-file output and refusal unchanged.

## Non-goals

No application, package-graph expansion, dynamic binding inference, Git or
program execution, or synchronization with external writers.
