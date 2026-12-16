## Why

Following a pinned commit did not constrain the worktree bytes compiled by an ordinary build. A local cache edit could produce a different Wang archive without changing any selected lock or Git commit.

## What Changes

- Bind ordinary pinned Git sources, manifests and declaring locks to regular files in the selected local Git tree before use.
- Keep optional absence, Windows checkout text rendering, and polling observations explicit.
- Preserve existing acquiring and update paths, unpinned inputs and the installed archive verifier's independent checks.
