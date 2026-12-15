## ADDED Requirements

### Requirement: Proved local strong replacement on Win64

For a checked nonescaping mutable local Rc<int64> or Arc<int64>, the default self-linked Windows x64 backend without plugins MUST evaluate a proved same-type New or local Clone once before replacing the slot and releasing its old strong reference. Each normal lexical exit MUST release the current owner once. This rule grants no permission to general assignment of handles.

#### Scenario: A new value reads the old payload
- **WHEN** the right-hand constructor reads the previous owner's value
- **THEN** that read precedes release and the previous weak observer expires after the store if that slot was its last owner.

#### Scenario: A clone shares ownership
- **WHEN** the right-hand side clones a proved local of the same family, even the destination itself
- **THEN** the retain precedes the old release and every surviving slot keeps exactly its own reference.

#### Scenario: Branch, range and early exit
- **WHEN** a replacement reaches a branch join, range backedge, break, continue, normal block exit or early return
- **THEN** cleanup reads the live value for that path and releases only the slots whose lexical scopes end.

#### Scenario: A value has no eligible source
- **WHEN** ownership is borrowed from a parameter or the store uses a plain alias, a forwarded result or an unproved payload
- **THEN** this local replacement rule grants no native store.
