## ADDED Requirements

### Requirement: A bounded Unit parity wait must name one selected capture

The isolated compiler SHALL authenticate a four-iteration parity selector over two distinct checked Task captures. The scheduler MUST select one target using its certified epoch and SHALL NOT evaluate the Wang predicate or register the unselected operand.

#### Scenario: A repeated PC chooses a previously terminal target

- **WHEN** the four iterations select slots 1, 2, 1 and 2
- **THEN** each epoch SHALL consume a separate terminal observation for the selected handle and commit at most one scalar update.
- **AND** the final transition SHALL retire the lexical counter before observing the last Task.

#### Scenario: A matching descriptor has lost its proof

- **WHEN** the operand, induction binding, ordered arms, masks or local effects disagree with the checked plan
- **THEN** admission SHALL reject the program even when the compact selector and edge words are unchanged.

#### Scenario: The two capture roles alias

- **WHEN** the direct call repeats the same argument or two names refer to the same actual Task
- **THEN** the implementation MUST reject the alias before publishing a wait on either role.
