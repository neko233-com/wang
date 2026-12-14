## Why

Two stable candidates reached late Rust tests before a changed capabilities scope was found stale. Old OpenSpec delta errors also appeared after lengthy executable tests.

## What Changes

- Run strict OpenSpec before native build.
- Check the fresh CLI capability catalog and Wang formatting before full Rust regression.
- Keep all executable tests, race counts, checks and same-SHA release receipts unchanged.

## Capabilities

No product behavior changes.

## Impact

Windows local validation ordering and helper only, no GitHub Actions or cross-platform work.
