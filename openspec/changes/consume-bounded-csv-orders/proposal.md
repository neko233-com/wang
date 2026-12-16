## Why

The existing order report reads a full text file before checking its scalar
limit and accumulates all parsed rows before validating the ledger. A real
Win64 application can opt into an already bounded byte reader and the
pure-Wang incremental CSV decoder without a new runtime capability.

## Scope

- Add a Win64 bounded CSV option to the existing example, preserving its
  whole-text CSV and YAML behavior.
- Reuse the existing signed decimal aggregation, duplicate rules, filtering,
  and JSON reporter. Hold one admitted byte buffer and the final ledger; pass
  parsed rows to the accumulator per decoder window.
- Author tiny split/error cases. Consolidated Windows testing is pending.
