## ADDED Requirements

### Requirement: Built-in Result error arm is spelled Result.Error

The built-in scalar `Result` MUST expose its error arm as `Result.Error(payload)` in constructor and match-pattern positions, and diagnostics that list missing variants MUST name `Result.Error(_)`.

The removed built-in spelling `Result.Err` MUST be rejected during checking with diagnostic code `E_RESULT_ERR_REMOVED` in constructor calls, bare value references and match patterns.

#### Scenario: Construct and match the error arm

- **WHEN** a function returns `Result<int32, int32>` with `Result.Error(-3)` and the caller matches `Result.Ok(v)` / `Result.Error(e)`
- **THEN** checking succeeds, the VM and native execution return `-3`, and the internal tag word is identical to the previous error arm

#### Scenario: Old spelling is rejected explicitly

- **WHEN** source writes `Result.Err(0)` as a value constructor, `let r = Result.Err;` or `Result.Err(e)` in a match pattern while no user declaration named `Result` shadows the built-in
- **THEN** checking fails with `E_RESULT_ERR_REMOVED`

#### Scenario: User enum named Result keeps its own variants

- **WHEN** a module declares `enum Result { Ok = 0, Error = 1 }` or `enum Result { Ok = 0, Err = 1 }` and matches its own variants
- **THEN** checking succeeds and the enum values resolve as before