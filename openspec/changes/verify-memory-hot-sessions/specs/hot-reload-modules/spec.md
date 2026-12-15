## ADDED Requirements

### Requirement: Checked in-memory hot service generations

An opt-in VM service session MUST install only its own fresh, compatible, checked source generation at an idle boundary.

#### Scenario: Intake is closed over caller-trusted input
- **WHEN** a host supplies one UTF-8 manifest and 1–1024 named UTF-8 source files
- **THEN** their combined byte count including names is at most 16 MiB and each canonical relative slash-separated .wang name is at most 1024 bytes
- **AND** checks reject missing, duplicate, unreachable or escaping files, ambiguous aliases, package imports, dependencies, hooks, profiles and external bindings without fetching or resolving any outside source

#### Scenario: A stable service changes implementation
- **WHEN** a replacement preserves the package namespace, version, entry and all installed service IDs and exact scalar signatures
- **THEN** dispatch follows the checked declaration of each local wsym1 ID on the new graph even if names or module numbers changed
- **AND** prepared candidates neither initialize nor call anything, and the current service may process more calls until commit
- **AND** only scalar globals with no initializer or direct non-interpolated literals are eligible, and successful commit preserves the latest value of each prior hot slot

#### Scenario: An offer cannot replace this generation
- **WHEN** a single-use proposal is foreign or stale, the policy would widen, a service or hot slot would lose its matching contract, or VM installation fails
- **THEN** there is no successful commit receipt, and the current code, policy, generation and state stay installed
- **AND** matching revision digests or sequence numbers never authorize publication

#### Scenario: Retirement does not keep a session alive
- **WHEN** an installed call returns and replacement commits, or the owner drops its session
- **THEN** a pending proposal retains neither the previous checked program nor the host
- **AND** a proposal for the previous generation can no longer commit
