## ADDED Requirements

### Requirement: Direct nominal scalar generic methods

The compiler MUST instantiate a supported marked single-parameter scalar
method only at a checked direct call on a nongeneric concrete class without
interface dispatch. It MUST preserve nominal receiver identity, emit the
checked concrete user method body and preserve the ordinary receiver calling
and evaluation convention. A known bool self field MAY control a branch.
The same scalar specialization and template bounds MUST apply.

#### Scenario: Actual direct method has a concrete result
- **GIVEN** a marked method selecting two T inputs through a known bool receiver field
- **WHEN** VM and strict native run its checked concrete float64 or bool call
- **THEN** the receiver is evaluated once and both backends observe the concrete result
- **AND** same-named methods on distinct classes do not share an instance

#### Scenario: A method instance cannot escape its proof
- **GIVEN** an interface or generic class, an unsupported body, or a task target use
- **WHEN** ordinary checking resolves the marked method
- **THEN** it rejects the use rather than falling back to an erased body
