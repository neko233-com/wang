## MODIFIED Requirements

### Requirement: A value slot cannot be initialized with a statically void result

The checker MUST reject a statically `void` type used as an array element, an ordinary generic argument or an interface parameter, even in an otherwise unused declaration. It MUST issue a diagnostic before returning a recovery type. A missing value MUST NOT become a value via inference, a dynamic slot, a generic placeholder or a cast to `any`. A sequence mapping callback MUST produce a value.

#### Scenario: An apparent value is absent
- **WHEN** a field has type `[void]`, a generic argument in `Map<string, void>` has no value, or a `void` call supplies an inferred array element, an explicit `any` slot or return, a strong owner, an arena slot or a dynamic field
- **THEN** checking MUST fail with `E_VOID_VALUE` at the offending type or producer. A typed `Option` payload still has its own restrictions and diagnostics.

#### Scenario: Every path has a value
- **WHEN** one arm omits a required field, a function returns a value on only one of several reachable branches or only inside a possibly empty loop, or a match omits `Option.None()`
- **THEN** the existing constructor, return or match checks MUST reject the incomplete program; a written `void` expression under `any` is not a substitute for a value.

#### Scenario: Statements and absence are distinct
- **WHEN** a script with no explicit return ends in a semicolon-free `void` call
- **THEN** only the synthesized script echo return MAY consume that no-result expression without echoing an extra value. Explicit returns in source functions remain checked. Void statements, valid dynamic values, initialized containers, and exhaustive matches distinguishing `Some(0)` from `None()` MUST retain their meanings.

## ADDED Requirements

### Requirement: Definite value returns on proven control edges

After checking all statements, an unannotated synchronous non-generic module function MAY additionally establish a required return by following proven Boolean edges. The proof MUST consider both outcomes of an unknown branch. A loop cannot prove a return merely by not terminating. Existing return checks and generic declaration proofs MUST remain available independently.

#### Scenario: A required value on every reachable edge
- **WHEN** a literal Boolean, negation or left-to-right short circuit determines an if edge or proves entry into a while whose first iteration always returns a value
- **THEN** the checker MUST accept a complete return without a dummy fallback; every expression, constructor, return and match arm still has to type-check, including skipped ones.

#### Scenario: A jump is not a return
- **WHEN** the only return depends on a potentially empty loop, follows a possible break or continue in the same iteration, or requires another iteration
- **THEN** the additional proof MUST NOT certify the result. A break leaves only its own loop. A reachable continue, a backedge, an unknown while condition or a for range is outside this proof.
