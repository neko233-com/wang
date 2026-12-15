## ADDED Requirements

### Requirement: A checked byte window can produce an owned UTF-8 snapshot

`Bytes.SnapshotUtf8Window` MUST require concrete `bytes` and signed bounds under the existing Bytes capability. Evaluate all three operands once in source order. The selected half-open range must satisfy `0 <= start <= end <= Len()` and have at most `int32.max` bytes. Check geometry before UTF-8. Report the first invalid sequence's lead offset relative to the selected start. Success returns immutable text without publishing a view. NUL and BOM remain data.

#### Scenario: A window ignores its surrounding bytes
- **GIVEN** a concrete buffer whose selected window contains a BOM, NUL, and text, with malformed UTF-8 outside it.
- **WHEN** the selected window and a separate empty end window are converted, then the owner is modified.
- **THEN** the first result retains its exact bytes; the empty result is valid; no outside byte is decoded.

#### Scenario: The incremental decoder returns independently owned text
- **GIVEN** a validated prefix ends inside a scalar and a later packet window completes it.
- **WHEN** the caller changes the original pending-byte source, receives a budget refusal, and retries with the correct limit.
- **THEN** the original pending suffix and stream position are preserved through the refusal; the admitted result contains only the completed UTF-8 bytes.
