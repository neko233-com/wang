## ADDED Requirements

### Requirement: Closed checked generic integer addition

A marked one-type free function MAY return the sum of its two distinct
bare type-parameter inputs. Direct calls MUST infer the same concrete
signed or unsigned integer type and execute the normal width-wrapping
addition on both backends. Other operand types and forwarding into
this template MUST fail checking.

#### Scenario: Both concrete calls wrap
- **WHEN** direct calls add 127 and 1 as int8 and 255 and 1 as uint8
- **THEN** the checked private instances produce -128 and 0 respectively in VM and native execution

#### Scenario: Unproved operands are refused
- **WHEN** the operands are bool, float, any, mixed widths or types, or forwarded from another template
- **THEN** ordinary checking refuses the call without an erased fallback
