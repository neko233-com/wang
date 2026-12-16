## ADDED Requirements

### Requirement: Qualified scalar template forwarding

An admitted plain free template MAY return one direct call to an admitted plain free template in the same module. The checker MUST map each callee slot to an exact caller slot, require fixed operands to have identical types, and preserve the declared result slot. Existing cycle, hop and instance limits MUST apply; neither an erased call nor inference from equal concrete types is allowed.

#### Scenario: Permuted and repeated slots select a concrete helper
- **GIVEN** a plain forwarding template that permutes its inputs and forwards two inputs of the same slot
- **WHEN** it is checked for two ordered concrete tuples
- **THEN** each call targets the concrete helper with the corresponding mapped tuple and preserves the declared result

#### Scenario: Equal concrete types cannot hide a wrong result role
- **GIVEN** a forwarding template whose mapped result belongs to a different caller slot
- **WHEN** both caller slots are used with the same concrete type
- **THEN** checking rejects the template before emitting a concrete or erased call
