## ADDED Requirements

### Requirement: Direct imported scoped byte reader

A checked scoped Bytes read window MAY name a public ordinary Wang reader through a direct unshadowed import alias. The compiler MUST bind the resolved module's exact function and apply the existing signature, body, owner and range checks without exposing the view.

#### Scenario: Same-spelling readers have independent identities
- **WHEN** two imported modules export the same reader name or a caller renames an import alias
- **THEN** VM and native run the reader from the selected import, without changing the owner backing or window lifetime.

#### Scenario: A qualifier or body does not prove a scoped reader
- **WHEN** the qualifier is shadowed, the reader is private/dynamic/foreign/generic, or the selected body can store, write, retain or pass the borrowed view
- **THEN** checking rejects the call before execution and reports a body error in the selected module when applicable.
