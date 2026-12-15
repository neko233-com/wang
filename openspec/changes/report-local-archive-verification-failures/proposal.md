## Why

`verify-lib --json` puts every failure in one opaque string even when the reference checker already knows the exact file, code and span. An agent cannot select a safe next action without parsing human text.

## What Changes

- Add a stage and any available structured reference diagnostics to the existing unverified JSON document.
- Keep the legacy error, exit convention, successful comparison documents and human output.
- Preserve the existing pure local comparison: no new reads for the report, no candidate decoding or project execution, and no changes to files or acquisition behavior.
