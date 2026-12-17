## ADDED Requirements

### Requirement: Checked ordinary JSON float conversion

The ordinary checked JSON float decoder MUST distinguish numbers, text
and other JSON types. Native finite numeric slots SHALL use their
declared value. Valid text SHALL use the existing exact native decimal,
special-value and provable extreme paths when available. Other valid text
MUST fail explicitly rather than using an approximate unchecked fallback.

#### Scenario: Exact numeric or verified text result

- **WHEN** the free function or method converts a finite ordinary JSON number or a verified numeric string
- **THEN** it evaluates the input once and produces the same numeric observation, including signed zero
- **AND** the VM can still parse valid strings outside the native verified domain

#### Scenario: Refuse invalid and unverified results

- **WHEN** ordinary conversion reads null, a Boolean, a container, malformed numeric text, or a valid native decimal outside the verified envelope
- **THEN** it fails before later ordinary evaluation, distinguishing the native envelope refusal from a malformed string
- **AND** ordered JSON and the legacy non-JSON string conversion are unchanged
