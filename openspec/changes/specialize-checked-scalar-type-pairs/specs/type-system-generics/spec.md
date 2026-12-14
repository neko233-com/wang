## ADDED Requirements

### Requirement: Two independent checked scalar type parameters

A marked free function MAY infer two independent scalar inputs. The checker
MUST key concrete bodies by qualified identity and ordered type tuple, bind
returns to the declared slot, and give both backends the concrete signature.
It MUST reject missing or conflicting evidence rather than erase the call.
Existing method, forwarding and instance limits remain.

#### Scenario: Operand order does not change the declared tuple order
- **GIVEN** a marked function carrying a float64 value and independently an int16 or bool value in two slots
- **WHEN** the direct calls infer the same qualified signature with concrete types exchanged
- **THEN** the native bodies are distinct private concrete signatures, and results agree with the VM

#### Scenario: Wrong and missing parameters cannot be silently erased
- **GIVEN** a declaration that returns the other slot, fails to infer one slot or attempts unsupported composition
- **WHEN** ordinary checking analyzes the declaration or direct call
- **THEN** it rejects the unsupported scope without emitting an erased body
