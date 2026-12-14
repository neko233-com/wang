## ADDED Requirements

### Requirement: A checked guarded break exits the counted resumable range

A bounded resumable range MAY contain one direct if condition { break; } after its checked leading await. The break SHALL target the enclosing checked range. A true guard SHALL clean current iteration locals, skip remaining iteration statements and later repeats, retire induction state and schedule only the existing outer convergence. A false guard SHALL retain the existing iteration behavior.

#### Scenario: The awaited target fails or is cancelled

- **WHEN** the current live continuation observes false for its awaited target and the guard uses that value to break
- **THEN** the continuation SHALL be able to reach its outer convergence without spuriously inheriting the target's cancellation.

#### Scenario: Parent cancellation wins after lexical exit

- **WHEN** a parent cancels after the break step but before its convergence delivery
- **THEN** the existing task lifecycle SHALL release the frame without executing the convergence.

#### Scenario: Unsupported transfer

- **WHEN** a guard hides suspension, has other then statements or an else arm, is nested or repeated, or uses a different transfer
- **THEN** ordinary checking SHALL reject the worker without a blocking fallback.
