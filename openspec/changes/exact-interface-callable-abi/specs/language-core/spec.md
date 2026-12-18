## ADDED Requirements

### Requirement: Exact callable ABI for nominal interfaces

Each method of an implemented interface MUST match the concrete method's resolved parameter types and modes in order and its result type, independent of parameter names.
General dynamic-value and FFI coercions MUST NOT serve as a substitute for an exact signature.
The concrete method MUST have a synchronous checked Wang body; foreign, missing and unmaterialized generic methods MUST NOT satisfy an interface.

#### Scenario: Exact imported contract and local ordinary implementation

- GIVEN an imported nominal interface with exact typed, any and readonly arguments
- WHEN a class supplies matching callable bodies whose parameters have different names
- THEN normal checking accepts the class and the ordinary interface calls

#### Scenario: Refuse an erased or uncallable implementation

- GIVEN an implementation whose erased argument/result or missing/incompatible body cannot provide the declared ABI
- WHEN Wang checks that class, even before any call occurs
- THEN it reports the declaration error before installing or invoking the candidate

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** Interface declarations MUST NOT silently discard async, method type parameters or nondefault parameter modes.
