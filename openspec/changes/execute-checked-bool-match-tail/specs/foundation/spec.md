## ADDED Requirements

### Requirement: Checked scalar Bool matching may terminate at a proven final literal

For a checked Bool subject, the exact-scalar projection SHALL make the final unguarded Bool literal unconditional only if an earlier unguarded literal covers its complement. It SHALL NOT discard later arms or change raw or general typed match patterns or diagnostics. Existing wildcard matches remain valid; other non-wildcard shapes do not gain this proof.

#### Scenario: Earlier complementary literal proves the terminal Bool edge

- **WHEN** checked scalar code matches a Bool with an unguarded arm for the complementary value before its unguarded final literal
- **THEN** the shared register CFG SHALL evaluate the subject once, evaluate applicable earlier guards and selected results in source order, and supply the final result without an impossible miss edge

#### Scenario: Complement is guarded or does not come from a literal

- **WHEN** only guarded arms or nonliteral expressions could cover the complementary value
- **THEN** the exact-scalar projection SHALL NOT synthesize a terminal Bool edge

#### Scenario: Provisional tail is not the actual final arm

- **WHEN** a Bool match has another arm after a candidate literal
- **THEN** the exact-scalar projection SHALL NOT truncate the later arm or change generic reachability diagnostics
