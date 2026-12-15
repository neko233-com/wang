## ADDED Requirements

### Requirement: Durable queries reconcile selected transitive Git pins

Durable identity consumers MUST require a matching application pin, if present, to agree with the declaring package's required Git commit.

#### Scenario: Application and declaring package select the same dependency

- **WHEN** stable source symbols, a provenance writer or a source-backed archive query follows a transitive Git edge
- **THEN** it MUST use the validated lock snapshots and require the declaring package's unique full commit and matching manifest reference
- **AND** a selected application row with the same dependency key and exact declared Git origin MUST be unique, have a full lowercase commit and identify the same commit before access to that leaf checkout
- **AND** disagreement or invalid selection MUST report a lock diagnostic without emitting identities, publishing a package or repairing the checkout

#### Scenario: Independent rows cannot select or supply a declaring pin

- **WHEN** the application has no exact row or only rows for another name or another origin
- **THEN** those rows MUST NOT prevent an independently proven declaring pin from being checked
- **AND** an application row MUST NOT replace a missing declaring pin, relax its reference check, or change ordinary path selection
