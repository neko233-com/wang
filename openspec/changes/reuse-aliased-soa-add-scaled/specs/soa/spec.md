## ADDED Requirements

### Requirement: Identical columns reuse the original scaled-add operand

After existing shape, column and window validation, Int32Table.try_add_scaled MUST reuse one original value for both operands when the source and destination index the same column. This applies to full SIMD blocks and scalar tails. Distinct columns MUST retain the original read order, and both paths MUST retain existing signed int32 result wrapping and store behavior.

#### Scenario: Full block and tail use original alias values
- **WHEN** a legal same-column interval spans complete groups of four rows and a short suffix
- **THEN** each packed group or scalar value is loaded once before its write, with arithmetic equivalent to applying the original add-scaled formula to the old value

#### Scenario: Distinct fields and rejected shapes keep their behavior
- **WHEN** the source and target columns are distinct, or the table shape or row interval is rejected
- **THEN** distinct valid columns preserve both original operand reads, whereas rejection returns false before payload reads or writes; neither behavior changes any column or row outside the accepted destination window
