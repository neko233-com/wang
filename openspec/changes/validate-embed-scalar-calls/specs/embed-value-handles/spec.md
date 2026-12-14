## ADDED Requirements

### Requirement: EH3 checked host argument admission

For arguments representable by the existing ABI, `wang_embed_call` MUST match arity and the selected function's boolean, integer, floating-point and string parameter channels before entering the function. A mismatch SHALL return `WANG_ERR_INVALID` without invoking the target, replacing the last result handle or changing the supplied output. Unsupported signatures and stale handles retain their existing status rules.

#### Scenario: A value fits a narrower parameter
- **WHEN** a correctly tagged signed or unsigned ABI integer fits the declared width
- **THEN** the function SHALL receive the original value, including at either boundary of a declared width

#### Scenario: Arity, scalar kind or width is wrong
- **WHEN** the host supplies a missing or extra argument, a different scalar channel, or an integer outside its declared range
- **THEN** the body or target callback MUST NOT run, previous result ownership SHALL be preserved and a corrected invocation SHALL still work

#### Scenario: A float32 parameter arrives through the double field
- **WHEN** the supplied kind is Float
- **THEN** float32 dispatch SHALL use single-precision rounding including signed zero, preserve explicit IEEE infinite and NaN inputs, and reject a finite input that rounds to infinity

#### Scenario: A previously returned container is passed back
- **WHEN** a live matching container token is used after a scalar call rejection
- **THEN** the original value SHALL still be accessible under the existing engine-local ownership rules
