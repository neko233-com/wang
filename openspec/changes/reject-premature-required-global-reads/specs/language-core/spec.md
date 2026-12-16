## ADDED Requirements

### Requirement: Checked reads of required global initializers
A global initializer MUST reject checked direct or transitively resolved synchronous reads of a required-initializer global that may not yet have completed its initializer under the execution schedule. Report E_GLOBAL_INIT_ORDER at the root's read or call. Valid early scalar defaults, assignment-only destinations, provably dead boolean branches and detached bodies are not premature reads.

#### Scenario: Hidden premature read through helpers
- **WHEN** an initializer directly calls a synchronous helper chain that may read a later required memview
- **THEN** ordinary checking rejects the sequence at the initiating call and identifies the declaration and read location.

#### Scenario: Valid defaults and earlier declarations
- **WHEN** an initializer reads a valid scalar default or an explicitly initialized handle that is already ready
- **THEN** the existing order and observable behavior remain unchanged.

#### Scenario: Imported dependency under the current schedule
- **WHEN** a module in an import diamond may use a required global before the current plan initializes its declaring module
- **THEN** checking rejects it rather than assuming the import graph implies a different schedule.

#### Scenario: Bounded checked scalar facts select cold dependency paths

- **WHEN** a cold branch, while condition, short-circuit operand, or match subject or guard is resolved by checked Boolean logic/equality, a checked literal integer comparison at one exact width, or checked integer-to-Boolean conversion
- **THEN** the dependency scan only follows possible successor paths, preserving the evaluation and dependency checks of every operand that can run. Signed and unsigned comparisons use the checked width and order, not a floating approximation.
- Unknown calls, variables, unsupported operands and exhausted proof budgets MUST remain conservative. Every branch and arm still undergoes ordinary type checking. This is not general constant evaluation or an exemption for an unready global on a live path.
