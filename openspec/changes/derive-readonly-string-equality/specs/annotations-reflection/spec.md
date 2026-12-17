## ADDED Requirements

### Requirement: Generated native Equals admits direct readonly strings

In the existing eligible Win64 native Server derive route, a direct readonly `string` field MUST be compared using ordinary exact UTF-8 byte equality in generated `@Equals`. An exact handwritten method MUST still win. This MUST NOT extend automatic equality to mutable string fields, optional strings, or reference containers, or widen other derives or runtime routes.

#### Scenario: Equal text and a difference after embedded zero

- **WHEN** separately constructed instances carry equal UTF-8 bytes and a third instance differs only after an embedded NUL
- **THEN** the derived method reports equal for the first pair and unequal for the changed pair

#### Scenario: Explicit override and refused shapes

- **WHEN** an exact handwritten method is present or an automatic request has unsupported fields, malformed arguments, or a conflicting method
- **THEN** the handwritten method takes precedence in the matching case and invalid generation requests are refused before publication
