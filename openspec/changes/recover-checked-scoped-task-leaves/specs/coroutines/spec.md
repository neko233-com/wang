## ADDED Requirements

### Requirement: Checked scoped leaf failure keeps linked task accounting
On Windows x64 MSVC, a resolved zero-capture `Task.LaunchScoped` site with the
checked leaf proof MUST keep its existing linked membership and use the proven
failure cleanup. The runtime MUST publish the child as Failed only after cleanup
and aggregate the same result in its parent without cancelling siblings.

#### Scenario: A checked failure does not cancel a waiting sibling
- **WHEN** a checked scoped leaf fails and its sibling is waiting on an ordinary channel
- **THEN** the child is Failed and the parent waits for the sibling
- **AND** the sibling can complete and the parent finally observes Failed

#### Scenario: Ancestor cancellation after recorded child failure
- **WHEN** the parent is cancelled after one linked leaf is already observed Failed while another linked child is still gated
- **THEN** the gated child observes cancellation, and the scope retains its recorded failure precedence

#### Scenario: Scoped site without the certificate
- **WHEN** an ordinary scoped launch uses an unproved worker shape
- **THEN** it does not acquire the checked leaf recovery behavior
