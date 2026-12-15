## ADDED Requirements

### Requirement: VM resources are not v1 class values

The C embedding ABI MUST NOT expose Task, CancellationToken or Channel as
class values. A directly declared resource argument or result MUST be
refused before invoking the function. Objects obtained dynamically MUST be
classified by their reserved identity before publication or registration.
Other items held by the same parent remain available.

#### Scenario: Resource signature on an entry

- **WHEN** a host call or eval entry has a direct resource signature
- **THEN** it returns UnsupportedValue without entering the body or replacing the active program

#### Scenario: An opaque parent contains a resource

- **WHEN** a caller selects the resource for a read, explicit retention or iteration
- **THEN** the operation returns UnsupportedValue without issuing a token, publishing item data or advancing the cursor
- **AND** a supported sibling remains readable and the parent can be released

#### Scenario: Host callback boundary

- **WHEN** a callback input is a runtime resource or the callback declares a resource result
- **THEN** the VM reports a host error without invoking that callback
