## ADDED Requirements

### Requirement: native ordered JSON slots have a closed local use domain

The native compiler SHALL prove ordered calls before cache lookup. Only checked New, Parse and Get results or their stable synchronous local aliases MAY supply an ordered receiver. Every other use MUST reject an unconverted slot. A matching Map or any annotation MUST NOT grant a slot proof. Text and scalar inputs require a separate proof and encoding. Codegen MUST refuse a missing or mismatched call certificate.

#### Scenario: parse preserves the root shape

- **WHEN** a local parse yields an array, scalar or null
- **THEN** Stringify preserves that root; an object-only operation reports an object error, not an empty map. Invalid syntax remains a parse error.

#### Scenario: genuine object aliases preserve ordered edits

- **WHEN** a local New result and an immutable alias update a key or remove a key through Json.Order
- **THEN** the same object retains first insertion order and literal keys, and a nested Get can feed the ordered accessors.

#### Scenario: ordinary map operations cannot observe or change raw slots

- **WHEN** an ordered alias is used as an ordinary receiver, operand, store, argument, branch value or return
- **THEN** native compilation fails before a cached object is used, regardless of whether the operation would read or write.

#### Scenario: shape does not grant permission

- **WHEN** an ordinary map, dynamic parameter or unknown value supplies an ordered receiver or unproven input
- **THEN** native compilation fails rather than interpreting an arbitrary word as a JSON pointer. VM behavior and ordinary map operations on ordinary maps remain unchanged.
