## ADDED Requirements

### Requirement: Synchronous direct downgrade returns

For a proved non-retaining direct Wang function whose returns are built-in downgrades of Rc<int64> or Arc<int64> parameters, the caller MUST keep each fresh strong argument alive through evaluation and the call, then release it once on normal return. Borrowed locals MUST NOT be released. The returned Weak<int64> observes the original owner without extending its strong lifetime.

#### Scenario: A temporary was the only owner
- **WHEN** a fresh Rc or Arc constructor supplies the only strong reference and the function returns its downgrade
- **THEN** the returned observer sees zero strong references and Upgrade returns None.

#### Scenario: A named owner survives
- **WHEN** an earlier clone remains live during a later argument and the function downgrades either of two parameters
- **THEN** each temporary is released on return, surviving locals remain usable, and Upgrade observes the selected value until its last owner leaves.

#### Scenario: The returned weak type alone is insufficient
- **WHEN** a return forwards a call, uses an alias, or lacks a matching built-in downgrade of a checked formal
- **THEN** this proof grants no temporary cleanup, even when a different return has the required shape.
