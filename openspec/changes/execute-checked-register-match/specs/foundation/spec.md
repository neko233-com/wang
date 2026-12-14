## ADDED Requirements

### Requirement: Execute bounded exact scalar matches in checked register programs

An eligible register function MAY lower a checked match with exact bool or concrete integer operands, value-type-identical scalar results, optional checked Boolean guards and a final unguarded wildcard. It SHALL evaluate the subject once, test patterns in source order, evaluate a guard only after its pattern matches, and execute just the winning result. All incoming result edges SHALL initialize the join; unsupported forms SHALL retain the existing path before effects.

#### Scenario: Ordered guarded action routing

- **WHEN** a synchronous integer action selector matches, fails its first guard then succeeds at a later arm
- **THEN** source and rechecked archives execute the checked register path and reproduce native effects and result, without rerunning any passed operand.

#### Scenario: Trap in the selected path

- **WHEN** an eligible matching guard or selected result fails
- **THEN** the original failure stops evaluation without executing a later arm or retrying in the structured VM.
