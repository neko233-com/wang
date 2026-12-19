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

### Requirement: EH4 checked embedded callback results

For a registered C callback the embedding VM MUST honor a nonzero callback status before decoding output. After success, it MUST check the selected extern declaration's void, boolean, integer, floating-point or string result kind before reading any payload. A mismatch MUST stop the call before the next Wang statement or result publication. This is not a rollback of effects already performed.

#### Scenario: A borrowed result is copied during the call

- **WHEN** a string callback echoes a sized UTF-8 argument containing an embedded zero
- **THEN** the VM copies the bytes while the argument is still alive, and a nonempty string requires readable, non-null storage

#### Scenario: A successful callback returns the wrong channel or range

- **WHEN** the reply has an incompatible kind, an out-of-range integer or a finite number overflowing float32
- **THEN** `wang_embed_call` reports `WANG_ERR_RUNTIME` and a diagnostic, without overwriting the caller's output or replacing its previous result token
- **AND** the host callback already ran, its side effects remain, and a corrected call can succeed

#### Scenario: The same registered name has distinct checked declarations

- **WHEN** two loaded modules declare the same callback name with different integer results or their declarations change after successful hot replacement
- **THEN** the VM checks the selected declaration, not the first signature seen; signed and unsigned kinds remain distinct

#### Scenario: The reply is representable

- **WHEN** an accepted reply matches a scalar or void declaration
- **THEN** void uses the void kind, booleans use zero or nonzero, integers must fit, and float32 uses single-precision rounding with signed zero and explicit IEEE infinite and NaN values preserved

### Requirement: EH5 explicitly retaining an embedded child

The C host MUST be able to retain a sequence element, map value or class field that is itself an array, list, map, set, queue or class instance. Each success MUST issue an independent, engine-local token for the same backing cell. An ordinary read or iteration MUST NOT implicitly acquire a token. Retaining a child MUST NOT change the last call result token.

#### Scenario: Ownership follows a selected value, not a slot

- **WHEN** a host retains the same child twice and mutates it through one token
- **THEN** another holder sees the mutation, including Wang when passed a live token
- **AND** replacing the slot or releasing the parent or one token does not invalidate a different retained token

#### Scenario: A retain cannot publish a child

- **WHEN** a host selects a scalar or JSON child, a missing entry, or a released or foreign parent
- **THEN** the operation reports unsupported value, invalid selection or stale handle respectively, without publishing a token or writing the output
- **AND** the existing entries can still be read and released independently

#### Scenario: Choosing a string key

- **WHEN** the key length is positive
- **THEN** the host supplies exactly that many UTF-8 bytes, including any embedded zero
- **AND** with zero length, a non-null pointer denotes a NUL-terminated key and a null pointer denotes the empty key

### Requirement: EH6 cold initialization failures have runtime status

After source or archive checks, an error evaluating a global initializer MUST return `WANG_ERR_RUNTIME` (4) and notify the configured diagnostic callback with that code. The engine MUST keep the previous program, globals and owned result handles. The decision MUST use the failing stage, not diagnostic text.

#### Scenario: A configured extern declines initialization

- **WHEN** a checked global initializer calls a registered host function that returns nonzero during `wang_embed_eval` or `wang_embed_load_bytecode`
- **THEN** both entry points report runtime failure, with the candidate's source location and cause
- **AND** the source result slot is untouched and the previous engine state is usable; the callback itself is not undone

#### Scenario: Admission and application outcomes are distinct

- **WHEN** parsing, checking, archive validation or VM cold preflight rejects a candidate
- **THEN** the existing compile status (3) applies, without evaluating any candidate initializer

#### Scenario: A recoverable application error stays in Wang

- **WHEN** a Wang function handles a normal `Result.Error` internally and returns a supported scalar
- **THEN** the call succeeds without a runtime diagnostic
