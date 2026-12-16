## Why

An ordinary ABI2 archive can carry a checked source member whose name matches an embedded package. Reopening must preserve the producer's module graph rather than silently substitute the compiler's package for a supplied entry or file import.

## What Changes

- Resolve the ABI2 entry, quoted file imports, and explicitly linked package targets against supplied archive members.
- Preserve embedded resolution for a bare package import with no archived link, separately from a supplied member of the same name.
- Report missing supplied import targets at the importing archive source. Keep the archive envelope, baked capability checks, and restricted Embed and nonarchive loader behavior unchanged.

## Impact

- Affects ordinary checked ABI2 reopening and its VM consumers.
- No ABI or wire format change.
