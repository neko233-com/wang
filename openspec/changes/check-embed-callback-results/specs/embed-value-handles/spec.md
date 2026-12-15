## ADDED Requirements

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
