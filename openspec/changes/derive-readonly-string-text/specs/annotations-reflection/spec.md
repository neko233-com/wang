## ADDED Requirements

### Requirement: Generated native text formatting admits direct readonly strings

In the existing eligible Win64 native Server route, generated `@ToString(type = text)` MUST insert direct readonly `string` fields in declaration order without escaping or UTF-8 normalization. An exact handwritten method MUST still win. This MUST NOT widen JSON, mutable or optional fields, containers, reference fields or supported runtime routes.

#### Scenario: Exact text survives repeated formatting

- **WHEN** a generated method reads an empty string or UTF-8 containing an embedded NUL, quotes or backslashes
- **THEN** the complete string is included verbatim on each call without consuming the original field

#### Scenario: Explicit override and refused automatic fields

- **WHEN** a matching handwritten method exists, or automatic formatting requests an unsupported field
- **THEN** the handwritten method wins in the matching case and invalid generation is refused before publication
