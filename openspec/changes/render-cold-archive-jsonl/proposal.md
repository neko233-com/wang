## Why

An explicit non-watching archive run currently chooses the text-only archive
branch before inspecting the requested diagnostic format. Consumers reading
JSON lines see an installation banner on success and text on failure, even
when the VM supplied structured locations and stack notes.

## What Changes

- Route only a non-watching archive with explicit JSON diagnostics through
  the ordinary interpreter archive opener and a shared CLI result renderer.
- Preserve successful application output and status, including nonzero returns.
- Check normal Result/Option outcomes and fatal diagnostics against one
  source, a standalone archive and a native image from that source.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `tooling-lsp`: single-run archive diagnostics in the existing JSONL format.

## Impact

CLI dispatch, diagnostic presentation, one bounded Windows fixture and
documentation. No source language, archive schema, loader policy, host ABI,
native runtime or watch-lifecycle changes.
