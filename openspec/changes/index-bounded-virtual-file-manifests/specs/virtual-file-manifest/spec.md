## ADDED Requirements

### Requirement: Bounded lexical virtual file manifests

The Wang fs index SHALL normalize each relative file independently under its common lexical base and enforce explicit file, raw-byte, and joined-key limits plus existing per-path bounds. Success SHALL return keys in declaration order. Failure SHALL return no keys, with the offending ordinal or a base-level error. No filesystem I/O or authorization SHALL be inferred.

#### Scenario: Raw and canonical byte totals differ

- **WHEN** members use mixed separators or include multibyte characters under a nonempty base
- **THEN** the raw limit SHALL count the supplied bytes and the joined-key limit SHALL count each canonical joined key including its base and slash

#### Scenario: A member leaves its declared resource root

- **WHEN** a member tries to consume the base or denotes its root
- **THEN** the index SHALL reject it and return no keys

### Requirement: Stable virtual file conflicts

The index SHALL reject duplicate normalized keys and a file that is an ancestor of another file in either declaration order. The conflict SHALL report the failing declaration and the first conflicting earlier ordinal. Equality SHALL preserve case and Unicode spelling; this is not OS file identity.

#### Scenario: A descendant was declared before its file ancestor

- **WHEN** two descendants were listed before a file declaration for their common ancestor
- **THEN** the index SHALL reject the ancestor and identify the first listed descendant without publishing earlier entries

#### Scenario: A name only shares a textual prefix

- **WHEN** two names share text but not full path components
- **THEN** they SHALL remain independent keys
