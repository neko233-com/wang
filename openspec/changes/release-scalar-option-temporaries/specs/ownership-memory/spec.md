## ADDED Requirements

### Requirement: Scalar Option observers release proved temporary arguments

A direct, synchronous Wang observer proved not to retain its integer Rc/Arc arguments and returning only checked non-owning scalar Option constructors MUST keep each fresh argument alive through later argument evaluation and the call. On normal return the caller MUST release each such argument once, without releasing borrowed locals or changing the returned tag or payload.

#### Scenario: A later operand sees the clone
- **WHEN** a local clone precedes a weak observer count in the argument list and the callee returns Some(0)
- **THEN** the count includes the clone at evaluation, returns to baseline after the call, and the result differs from None.

#### Scenario: Multiple owners and a wide result
- **WHEN** a proved observer of integer Rc and Arc arguments returns a signed 64-bit payload or takes its empty return
- **THEN** both paths restore the original ownership counts while preserving the complete scalar result.

#### Scenario: An Option type is not sufficient
- **WHEN** a return can carry an owner, constructor shape is not proved, or the call can alias, transfer, store or forward a reference
- **THEN** this proof grants no cleanup, and the existing Result.Try rules are unchanged.
