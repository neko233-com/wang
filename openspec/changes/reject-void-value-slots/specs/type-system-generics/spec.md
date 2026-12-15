## ADDED Requirements

### Requirement: A value slot cannot be initialized with a statically void result

The checker MUST reject a statically `void` type used as an array element, an ordinary generic argument or an interface parameter, even in an otherwise unused declaration. It MUST issue a diagnostic before returning a recovery type. A missing value MUST NOT become a value via inference, a dynamic slot, a generic placeholder or a cast to `any`. In particular, a `void` call cannot initialize an inferred sequence, a strong owner, an arena slot, a dynamic field or an explicit `any` return. Mapping a sequence requires a callback which produces a value.

#### Scenario: An apparent value is absent
- **WHEN** a field has type `[void]`, a generic argument in `Map<string, void>` has no value, or the producer for an inferred array, an explicit `any` slot or an owning allocation returns `void`
- **THEN** checking MUST fail with `E_VOID_VALUE` at the offending type or producer. A typed `Option` payload still has its own restrictions and diagnostics.

#### Scenario: Every path has a value
- **WHEN** one arm omits a required field, a function returns a value only from a conditional branch or a possibly empty loop, or a match omits `Option.None()`
- **THEN** the existing constructor, return or match checks MUST reject the incomplete program; a written `void` expression under `any` is not a substitute for a value.

#### Scenario: Statements and absence are distinct
- **WHEN** a script with no explicit return ends in a semicolon-free `void` call
- **THEN** only the synthesized script echo return MAY consume that no-result expression without echoing an extra value. Explicit returns in source functions remain checked. Void statements, valid dynamic values, initialized containers, and exhaustive matches distinguishing `Some(0)` from `None()` MUST retain their meanings.
