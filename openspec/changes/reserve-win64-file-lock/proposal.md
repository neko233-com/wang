## Why

An atomic replacement protects a single commit, not a read/update/publish sequence shared by two writers. The old Windows lock token only kept a file open. The VM also truncated a pre-existing lock file on acquisition.

## What changes

Use a no-truncate, nonblocking OS sharing reservation for the checked Windows lock operation. Accept only ordinary local lock files through the existing sandbox checks, and confirm the held handle before publishing a token. Leave stream operations, non-Windows behavior and the public operation numbers unchanged.

## Out of scope

No archive format or ABI change, implicit cleanup by deletion, byte-range lock, network filesystem, race-proof path traversal or cross-platform signoff.
