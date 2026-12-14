## ADDED Requirements

### Requirement: Effects on uninstantiated class members

A compiler MUST validate effect annotations on source class fields and
methods even when they have no executable definition. It MUST report
the same target diagnostic and annotation span as an equivalent
nongeneric unsupported target; ordinary metadata is unaffected.

#### Scenario: An ignored clock helper does not make a valid contract
- **WHEN** a metadata-only generic class method advertises Deterministic and calls an unannotated clock helper
- **THEN** ordinary checking diagnoses its source annotation as E_EFFECT_TARGET without emitting an erased method

#### Scenario: Explicit seed computation still works
- **WHEN** a verified integer kernel completes with the same explicit seed on each backend
- **THEN** it yields the same value; external cancellation is not a completed result
