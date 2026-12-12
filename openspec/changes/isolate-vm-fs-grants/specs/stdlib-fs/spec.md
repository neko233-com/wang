## ADDED Requirements
### Requirement: VM-local grant lifetime
Independent interpreter VMs SHALL NOT grant or revoke filesystem permissions on each other's behalf. A root VM and its scheduled workers MUST share a grant set, including on hot reload.
#### Scenario: Concurrent tests
- **WHEN** two independent VMs interleave grant and revoke operations on the same permission
- **THEN** each observes its own changes only
#### Scenario: Worker task
- **WHEN** an interpreter task queries the root VM's capabilities and changes one
- **THEN** parent and worker observe the same set and unrelated VM permissions are unchanged
