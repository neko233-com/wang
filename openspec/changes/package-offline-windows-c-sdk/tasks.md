## Implementation

- [x] Add the explicit offline verifier and fixed Windows x64 C SDK ZIP builder.
- [x] Add a bounded inert fixture and document independent input approval.

## Verification

- [x] Run the isolated inert fixture; confirm deterministic bytes and fail-closed cells.
- [x] Validate the scoped change; canonical distribution adoption is separate.
- [x] From one genuine approved producer, package twice and compare exact ZIP bytes.
- [x] Extract only the fixed entries and build/run the C smoke against the extracted SDK.

The real SDK was checked locally on Windows x64. Installer and release verification remain separate.

See the [W77 local evidence](../../../docs/windows-w77-validation.md) for actual scope and receipts.
