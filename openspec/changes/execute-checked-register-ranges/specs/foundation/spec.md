## ADDED Requirements

### Requirement: Checked register ranges and local writes

Eligible synchronous scalar helpers SHALL execute signed int64 exclusive ranges and checked local scalar stores in the private register VM. The VM SHALL admit only guarded induction backedges with private range state and typed register operands definitely initialized along every reaching edge. No public bytecode input or ABI is added.

#### Scenario: Signed range, shadowing and transfers

- **WHEN** source and its checked archive execute a supported signed int64 range with local copies, writes, guarded break/continue and nested scopes
- **THEN** both perform the same ordered bound and body effects and produce the same results as the checked Windows PE, including empty/descending ranges and a bound equal to the largest int64.

#### Scenario: Loop operand fails

- **WHEN** a checked scalar operation traps after earlier effects in a range
- **THEN** the VM and native executable stop before later operands or iterations, and already-executed effects are not repeated.

#### Scenario: An edge or mode is not proven

- **WHEN** a private program contains a mismatched backedge, bypasses its guard, or can read a register missing an incoming write
- **THEN** validation rejects that program before dispatch.
- **AND WHEN** ordinary source uses a valid unsupported construct or is invoked in an excluded mode
- **THEN** it stays structured without a register invocation.
