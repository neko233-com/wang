## ADDED Requirements

### Requirement: Checked cleanup before unified handled Task failure
The proposed unified failure path for checked handled workers MUST prove the
failure successor and supported cleanup before publishing one immutable Failed
outcome. It MUST preserve operand order, stop later work after the first failure,
and report that failure once. It MUST keep scoped membership independent from
recovery and keep cancellation distinct. An unproven path MUST NOT enter this
checked recovery contract.

#### Scenario: Checked error stops later evaluation
- **WHEN** a supported checked worker or helper reaches an explicit Wang panic or a failing assertion before a later operand
- **THEN** the VM and native worker skip subsequent work, clean only initialized owners and publish Failed
- **AND** a live observer receives false from Join, sees IsFailed true and can continue

#### Scenario: Checked failure preserves scope membership
- **WHEN** a checked unlinked worker and a checked linked worker fail in separate executions
- **THEN** the unlinked failure is observable through its own Task without adding it to a parent's aggregate
- **AND** the linked failure reaches its existing scope through the normal terminal accounting without cancelling siblings

#### Scenario: Unproven path is not recovered implicitly
- **WHEN** a proposed checked worker requires a foreign, dynamic or unsupported cleanup edge
- **THEN** that edge is not admitted to the checked recovery contract and no backend uses a permissive failure fallback
