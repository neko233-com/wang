## Why

Game packets and file chunks often wrap text in non-text bytes. The existing scalar encoder allocates a buffer per scalar, and callers must slice or copy to prevent a scalar reader or validator from consuming the next field.

## What Changes

Add caller-owned UTF-8 scalar writes, bounded scalar reads, and incremental validation of explicit byte windows. Keep existing whole-buffer behavior and invalid-sequence rules.

## Impact

Pure Wang stdlib, focused tests, packet example, docs and stdlib-utf8 specification only. No new compiler primitive, ABI, dependency, permission or feature flag.
