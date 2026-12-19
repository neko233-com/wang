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

#### Scoped enum declarations

- **WHEN** official examples or new code declare a custom enum, the recommended style is the strong `Enum` prefix such as `EnumResult`
- **THEN** declarations such as `enum EnumResult { Ok = 0, Error = 1 }` or `enum EnumResult { Ok = 0, Err = 1 }` keep their own variants and never collide with the built-in `Result` family