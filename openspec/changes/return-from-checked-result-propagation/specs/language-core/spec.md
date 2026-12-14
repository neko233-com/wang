## ADDED Requirements

### Requirement: Direct checked return using Result propagation

`return Result.Ok(Result.Try(input));` MUST use the ordinary checked synchronous Result propagation plan with both outcomes returning. It MUST evaluate the operand once and clean local scopes on either return. Ok MUST be identical or losslessly widened with unchanged signedness. Err MUST retain its exact type and both arms MUST use the enclosing encoding.

#### Scenario: Forward a narrow signed success or an exact error
- **WHEN** the source carries a narrow signed minimum or an Err payload and the return has a wider Ok lane
- **THEN** the success keeps its signed value or the failure keeps its error, and the function does not execute later statements.

#### Scenario: No generic expression propagation
- **WHEN** a caller places Try in another nested expression, passes it as an ordinary call operand, or asks to narrow or change the signedness of the returned Ok type
- **THEN** checking reports a diagnostic; normal calls and existing local binding propagation are unchanged.
