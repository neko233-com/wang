## ADDED Requirements

### Requirement: Canonical module policy sets in native object keys

The opt-in checked native object key SHALL treat each module allow and
deny list as a set of exact names, including each named profile and
every resolved manifest used by the current build. It SHALL retain
actual set membership, selected profile identity, exact lock data,
ordered checked source and dependency identity, target, compiler and
pruning inputs. A hit SHALL NOT relax authorization.

#### Scenario: Equivalent policy list spellings
- **WHEN** existing policy names are only reordered or duplicated while the checked inputs, options, and compiler are otherwise unchanged
- **THEN** the build reuses a valid object, skips native emission and links a fresh executable

#### Scenario: Changed policy membership
- **WHEN** an allow or deny set gains or loses a name
- **THEN** the old object is not eligible; an unauthorized candidate fails checking before lookup
