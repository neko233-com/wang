## Why

The existing order report reads a full text file before checking its scalar
limit and accumulates all parsed rows before validating the ledger. A real
Win64 application can use the existing bounded byte reader and the pure Wang
incremental CSV decoder without a new runtime capability.

## Scope

- Add a separate Win64 source entry for bounded CSV. It shares argument and
  output code with the existing example; the portable package's native
  closure has no edge to the Win64 filesystem call or bounded CSV parser.
- Reuse the existing exact decimal aggregation, duplicate rules, filtering
  and JSON reporting. The app holds a bounded byte buffer, feeds decoded rows
  directly to the accumulator, and retains the final ledger. The host byte
  reader still uses a temporary hex/JSON envelope.
- Author small split/error cases. Consolidated Windows testing is pending.
