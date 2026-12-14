## Context

Package imports are represented by checked links; relative file imports resolve against the stored module name. An external package may be visited before a local module that occupies its candidate prefix. A single-pass first-claim policy cannot give local files priority.

## Goals / Non-Goals

Preserve checked module and package order, exact local names and package-relative paths. Do not modify imports, scan unused directories, loosen duplicate diagnostics, change the ABI or change the provenance scheme.

## Decisions

Classify each canonical source once. Populate names by module ID for local files, reserving the first directory under `deps/` used by each such file. Match the archive's slash-normalized, leading-`./`-stripped **case-sensitive** key, including on Windows. A folder such as `pkg01` is not `pkg1`. Queue external modules in checked order, then allocate one fresh `deps/pkgN` per canonical external root using a monotonically increasing counter, skipping reserved folders. Reuse the same prefix for all modules in the package. No set iteration determines output order.

A suffix on just the duplicate file would break relative imports. Reserving an occupied prefix as a unit keeps each dependency together even if the particular local file has a different basename. Keeping the existing name table as the only source for file names, entry and links prevents mismatches. Classification and allocation take linear expected time and auxiliary space in the checked graph.

## Risks / Trade-offs

Generated names can shift when checked project files occupy a generated namespace; the previous archive may already be unreadable. Rebuild that artifact. Unoccupied layouts retain their numbering. Existing duplicate archives are not repaired by the reader; corruption remains an error.
