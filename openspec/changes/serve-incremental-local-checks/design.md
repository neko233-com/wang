## Context

A syntax hit cannot authorize an import. A weak reference to a checked program
is reusable only while a caller owns that generation, all inputs are equal and
the new attempt has independently loaded and authorized the graph.

## Goals / Non-Goals

- Keep the selected local path, profile and ownership option fixed.
- Preserve the one-shot projection for supported local queries. Report failures
  per request, independently of later edits.
- Do not execute a program, follow Git dependency acquisition, or run hooks.
- This is not an editor daemon, cancellation protocol, OS sandbox, remote
  workspace, all-members mode, or persistent incremental artifact store.

## Decisions

Use the source watcher's existing syntax cache, checked graph comparator,
policy and exact lock snapshots. The CLI holds one successful build strongly;
it never returns that build on error. Recheck ownership even on a checked hit.
The executable, checker options and target stay fixed for this process. No
checked state crosses a process boundary.

Apply the local dependency admission rule inside the loader, before resolution
at every level. A top-level manifest scan is insufficient for a path dependency
that imports Git. Directory and explicit file invocation keep their normal
entry semantics; after discovery a different canonical root or input kind
requires a new session. Trusted local paths, links and mounts remain the
caller's responsibility.

The reader consumes at most 257 bytes to detect an oversized frame and never
reads arbitrary unbounded input into a line. Quit and EOF need no extra output.
Protocol errors are distinct from project diagnostics. Only the explicit mode
uses multiple documents; no background reader, watcher or session state survives
exit.

## Risks / Trade-offs

A session is synchronous. The owner controls the lifetime of an idle stdin
pipe. Bad input is terminal to avoid recovery from partially read frames.
A failed ownership check does not retain the candidate as a successful build.
No prior report or measured sample is evidence for this candidate.
