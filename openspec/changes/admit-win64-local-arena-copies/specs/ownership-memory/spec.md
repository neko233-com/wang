## ADDED Requirements

### Requirement: Win64 immutable local Arena owner copies

The ordinary self-linked Windows x64 MSVC backend SHALL allow an immutable
checked local Arena binding to copy another live immutable local Arena
owner, rooted in a resolved Arena.Begin binding. Each successful copy MUST
hold one frame-owner count and release it exactly once on lexical exit,
including break, continue and return. The copy only admits another such
binding and resolved Arena Alloc, Len and End receiver uses. Unsupported
uses MUST remain explicit refusals.

#### Scenario: Nonfinal local owner leaves

- **WHEN** an inner copy or copy chain leaves its scope without End
- **THEN** an outer owner and its existing slots stay live, without copying any slot data
- **AND** final owner release returns current backing once; weak slot references do not keep the backing alive

#### Scenario: Explicit End is shared without invalidating the owners

- **WHEN** one owner calls End while another alias exists
- **THEN** all owners observe an ended frame and backing is returned once
- **AND** the checked ended-frame refusal remains, and all existing references and owner descriptors can still retire
