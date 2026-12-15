## Why

A caller can select legacy JSONL on a workspace check, but human discovery and member summaries currently contaminate stderr. Agents cannot consume the stream one record at a time.

## What changes

- Route workspace discovery and per-member check failures through the existing diagnostic renderer.
- Preserve original diagnostics, adding only a workspace member note where there is a member. Keep check order, stdout progress and exit status.
- Do not change versioned queries, single-project output, default text, other commands or workspace discovery.
