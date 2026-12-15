## ADDED Requirements

### Requirement: Result fork retains only the live owner at its normal join
Default self-linked Windows x64 without plugins MUST accept one checked exhaustive fork with one immutable scalar Result.Try per arm, fresh replacement of the same proved outer Rc<int64> or Arc<int64>, and separate owned scratch. Err MUST keep its exact error and release only current owners in reverse order. Normal arm exit MUST release arm scratch, join with only the selected outer owner, and release it once at the function exit.

#### Scenario: The selected reservation fails
- **WHEN** one arm replaces the outer owner and its checked reservation returns Err
- **THEN** the running arm alone releases its scratch and replacement before returning its error, without reaching the join

#### Scenario: Either selected reservation succeeds
- **WHEN** the selected checked reservation returns Ok and its arm ends normally
- **THEN** arm scratch is released before the join, which reads and later releases only the chosen outer replacement

#### Scenario: An arm lies outside the fork proof
- **WHEN** an arm has a different owner, no owned scratch, a nonfresh replacement, another Try, nested control, or an extra return
- **THEN** the two-site fork ownership proof is not available
