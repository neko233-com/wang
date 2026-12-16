## ADDED Requirements

### Requirement: Checked scalar Bool matching may terminate at a proven final literal

The checked exact-scalar match projection SHALL permit a final unguarded direct Bool literal to yield its result unconditionally only when the subject has the exact checked Bool type and an earlier unguarded literal proves coverage of the complementary value. No later arm may be removed to establish that proof. The raw and general typed match plans SHALL retain their original patterns and diagnostics. Previously supported wildcard matches remain valid, while other non-wildcard scalar shapes do not receive this proof.

#### Scenario: Earlier complementary literal proves the terminal Bool edge

- **WHEN** checked scalar code matches a Bool with an unguarded arm for the complementary value before its unguarded final literal
- **THEN** the shared register CFG SHALL evaluate the subject once, evaluate applicable earlier guards and selected results in source order, and supply the final result without an impossible miss edge

#### Scenario: Complement is guarded or does not come from a literal

- **WHEN** only guarded arms or nonliteral expressions could cover the complementary value
- **THEN** the exact-scalar projection SHALL NOT synthesize a terminal Bool edge

#### Scenario: Provisional tail is not the actual final arm

- **WHEN** a Bool match has another arm after a candidate literal
- **THEN** the exact-scalar projection SHALL NOT truncate the later arm or change generic reachability diagnostics
