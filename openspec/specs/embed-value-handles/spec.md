# Embed value handles

## Purpose

Engine-scoped ownership of opaque values at the existing embedding C ABI.

## Requirements

### Requirement: EH1-engine-local-token-ownership — Stable numeric ABI, isolated live registries

An opaque value token MUST select only an entry owned by the live engine that issued it. A loaded Wang Embed library MUST NOT reuse an issued token after release or engine shutdown. Token 0 remains unissued. Allocation exhaustion MUST refuse with the existing internal error without registering a value or writing a caller result.

#### Scenario: The second engine has its own valid result
- **WHEN** two independently initialized engines each return an owned value
- **THEN** supplying one result token to an operation on the other live engine MUST report `WANG_ERR_STALE_HANDLE` (the kind query instead yields void)
- **AND** the refused stale operation MUST NOT write the output value, invoke the Wang function for a stale argument, or modify/release either engine's values

#### Scenario: Destruction does not recycle ownership
- **WHEN** the original engine is shut down and a replacement engine registers a new value
- **THEN** the older token applied to the replacement live engine MUST still be stale and the new token MUST work only in its own registry

#### Scenario: Host lifetime rules are unchanged
- **WHEN** a host acquires a value token
- **THEN** it MUST release it through the issuing live engine; the token is neither persistent data nor permission to access a destroyed or concurrently used engine pointer
