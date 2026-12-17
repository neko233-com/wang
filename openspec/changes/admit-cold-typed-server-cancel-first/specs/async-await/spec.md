## ADDED Requirements

### Requirement: Stock cold server cancellation of the first original ticket

Stock Windows x64 MSVC ABI 2 server pack and one-shot run MUST accept only
the checked two-Int32-slot cancellation shape: CancelAndJoin of the first
original ticket then await of the second. The existing capability ceiling,
exact root reproof and worker retirement MUST apply. This MUST NOT grant
a detached, hosted, embedded or native executor authority.

#### Scenario: Archive-only observation preserves the second result

- **WHEN** an archive contains the exact checked group and no external source is present
- **THEN** the second original result is delivered whether the first request wins or completion occurred first
- **AND** the owning command retires its workers before returning

#### Scenario: Refuse invalid tickets or capabilities before replacing files

- **WHEN** the selected ticket is swapped or the Task capability is denied
- **THEN** packing fails without changing the existing archive or sidecar

#### Scenario: Preserve the first hard diagnostic

- **WHEN** the second checked worker fails hard
- **THEN** the stock command emits one typed failure and no partial result
- **AND** the worker group is retired or the existing stock fail-stop policy is used
