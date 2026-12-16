## ADDED Requirements

### Requirement: Source eval preflights a requested checked byte-buffer result

When checked `wang_embed_eval` selects a main whose declared result is `byte[]` and the caller requests an ABI result, it SHALL return the existing unsupported-value status before installing the candidate or evaluating its initializers or main. The output slot, previous program, state and live handles SHALL remain unchanged. A null output SHALL retain its existing semantics of discarding the result.

#### Scenario: The same checked source is evaluated with or without a result slot

- **WHEN** the host first requests the checked byte-buffer result and later evaluates the same source with null output
- **THEN** the first call SHALL refuse before candidate effects, and the second SHALL be allowed to evaluate the source and discard the result
