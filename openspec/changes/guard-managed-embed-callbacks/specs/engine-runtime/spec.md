## ADDED Requirements

### Requirement: Managed v1 admission and callback ownership

The official C# wrapper MUST check the native ABI version before initialization and accept only v1. On a serialized, non-reentrant engine it MUST keep each active host delegate and the current diagnostic delegate alive through synchronous use. Only successful native replacement, clearing the diagnostic callback or completed shutdown may retire the corresponding managed root.

#### Scenario: A mismatched library is selected
- **WHEN** the selected library reports a version other than 1
- **THEN** creation MUST fail with the expected and actual version and MUST NOT call native initialization

#### Scenario: Two engines reuse names
- **WHEN** one engine replaces a host callback by its exact ordinal name
- **THEN** the old target MUST become collectible if no other owners remain
- **AND** callbacks for other names or other engines MUST keep working, including names differing only in case

#### Scenario: Registration fails
- **WHEN** the supplied name is empty, contains a NUL or cannot be encoded as strict UTF-8, or the callback is null
- **THEN** the live wrapper MUST reject it before native registration
- **AND** neither a preflight failure nor a failed native registration may publish a new root or retire an established one

#### Scenario: Diagnostics are replaced and the owner is disposed
- **WHEN** the owner replaces or clears the diagnostic callback, then disposes the idle instance
- **THEN** each retired diagnostic target MUST become collectible if otherwise unreferenced
- **AND** disposal MUST keep all remaining callback roots until native shutdown returns, then release them even if the wrapper remains reachable
