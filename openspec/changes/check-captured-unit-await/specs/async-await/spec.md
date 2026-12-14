## ADDED Requirements

### Requirement: One checked captured Unit suspension

The existing isolated compiler SHALL resolve an ordinary Unit observer from a direct immutable binding in main and authenticate exactly one awaited Task parameter before registration. It MUST NOT interpret a produced int32 child, a locally created deadline, a Join result or an undeclared alias as that captured Unit site.

#### Scenario: Distinct Unit terminal observation

- **WHEN** the observer matches a captured Task and assigns different int32 codes to Ready, Cancelled and Failed
- **THEN** the checked operation SHALL identify the exact parameter and await, and all three cases SHALL be payload-free members of the Unit family, not int32 outcomes.

#### Scenario: Race with retained Arc

- **WHEN** the 100-iteration direct observer races target readiness with waiter cancellation
- **THEN** each iteration SHALL deliver at most one value, each completed waiter SHALL deliver exactly one value of 37, and the final strong count of that iteration SHALL equal its baseline.

#### Scenario: Rejected substitution

- **WHEN** source aliases the Task, supplies a payload to Unit Ready, omits a terminal, performs extra work in a capture, requests a second suspension or issues a blocking send
- **THEN** the checker SHALL reject the program without a synchronous or alternate launch fallback.
