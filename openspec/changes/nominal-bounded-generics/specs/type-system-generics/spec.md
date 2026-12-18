## ADDED Requirements

### Requirement: Inferred nominal interface bounds on ordinary functions

A synchronous ordinary free function MAY declare exactly one type parameter with an interface bound written as T: Interface or T: module.Interface.
The bound MUST resolve to a visible checked interface.
The function MUST take the slot as at least one bare parameter, and otherwise use plain bool, integer or floating-point parameter and return types.
Bounded bodies MUST be checked against the interface even when uncalled.

#### Scenario: Direct bounded helper
- **WHEN** a helper uses an imported bound and calls its method on two separately
  inferred reference classes that declare that exact interface
- **THEN** it uses two private checked instances, even if the class names
  coincide, and repeated use of one class reuses that instance.

#### Scenario: Unsatisfied bound or unused bad body
- **WHEN** an input is erased, has only a matching method, declares a distinct
  same-named interface, or disagrees with another input of the same slot, or an
  unused body calls a method absent from the bound
- **THEN** checking fails without an erased implementation.

#### Scenario: Mixed typed root and ordinary bounded declaration
- **WHEN** a stock source, native or server pack preflight proves a typed task
  root and the source graph contains a valid bounded declaration, even unused
- **THEN** it MUST retain the original profile and reject before returning a
  checked executable or archive. Typed archive and private role checks do not
  accept the ordinary source allowance.

#### Scenario: Ineligible bounded signature and entry points
- **WHEN** code attempts multiple bound slots, class or interface methods with
  bounds, annotated, async, entry, extern or hosted declarations, non-scalar
  signature positions outside the bare slot, indirect function values, task
  targets or direct global-initializer calls
- **THEN** it is rejected without a different grammar interpretation or an
  exported/erased instance.

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** They MAY form scalar expressions, immutable scalar locals and conditional blocks, and they MAY invoke plain scalar methods of the bound directly on the constrained parameter.
- **AND** They MUST NOT fall back to class-only operations, erased values, or extension dispatch.
- **AND** Each invocation MUST resolve to one concrete class with the exact declared interface relationship and with all slot operands of its exact same nominal type.
- **AND** Each instance MUST share the existing checked direct-call specialization budget.
- **AND** VM and Win64 native execution MUST call the registered exact class implementation with unchanged ordinary evaluation and linkage rules.
- **AND** Ordinary ABI 2 MUST recheck the source and MUST NOT carry authority in an instance ID.
