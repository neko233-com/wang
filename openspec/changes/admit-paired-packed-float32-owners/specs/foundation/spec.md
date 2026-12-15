## ADDED Requirements

### Requirement: Two independent local packed binary32 owners

A checked ordinary synchronous free function MAY create up to two separately owned outer `PackedList<float32>` instances. Each constructor MUST have independent storage and a fixed checked identity within its current invocation. Direct aliases preserve that identity. Each owner may have one live packed window independently of the other. This does not admit arbitrary owners, generic lists, escaping borrows or a public ABI.

#### Scenario: Separate backings in the same invocation
- **WHEN** a function creates position and velocity lists and directly aliases each
- **THEN** reads, writes, length, capacity and growth apply only to the corresponding owner
- **AND** growth reloads that owner's storage and preserves the other owner's contents, capacity and live window
- **AND** on normal function exit both owned backings are released in reverse creation order; aliases and windows never release storage

#### Scenario: Two independent lexical intervals
- **WHEN** the position owner has an exclusive write window and the velocity owner has a read window, or the owners swap roles
- **THEN** both windows operate on their checked ranges with the existing evaluation and bounds rules
- **AND** same-owner conflicts still reject access through any alias; exiting one block ends only its own loans and preserves outer loans

#### Scenario: Refuse wider ownership
- **WHEN** a function declares a third packed owner, tries to acquire a second live window on the same owner, or tries to store or pass a packed owner or window
- **THEN** the checker rejects the program without adding any raw address, general handle or fallback to ordinary List
