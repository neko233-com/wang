## ADDED Requirements

### Requirement: Retain the checked C Embed archive module ceiling

A C Embed engine initialized with a nonempty checked package ceiling MUST commit the baked ABI2 module policy with its checked archive. Subsequent archive installs MUST reject widening before initialization, even for an unused capability. A failed install MUST retain the prior program, state and policy. Source evaluation MUST NOT reset the policy. Legacy and checked zero-count engines retain their behavior.

#### Scenario: Unused widening is rejected without changing the live program

- **WHEN** an otherwise valid archive grants one additional unused module
- **THEN** the checked engine returns a compile refusal with `E_HOT_RELOAD_POLICY_WIDEN` and retains its incumbent scalars.

#### Scenario: Failed narrowing rolls back policy and live state

- **WHEN** a narrower archive fails during initialization
- **THEN** the previous policy and values remain and a later candidate with that same previous policy can succeed.

#### Scenario: Narrowing persists across source evaluation

- **WHEN** a narrower archive commits and later source is evaluated successfully
- **THEN** an explicit replacement archive still cannot widen the accepted policy.
