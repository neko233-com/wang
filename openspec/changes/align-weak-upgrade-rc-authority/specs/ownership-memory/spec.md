## ADDED Requirements

### Requirement: A live Weak upgrade preserves the checked local strong authority

A live `Weak<T>.Upgrade()` MUST return the declared local `Rc<T>` for either Rc or Arc backing, retaining the same backing exactly once without constructing another independently owned payload. An expired weak handle MUST return the existing empty result without reviving the payload.

#### Scenario: Live upgrade from an Arc-backed weak integer handle

- **WHEN** an Arc-backed weak handle upgrades while the original control block has a live strong reference
- **THEN** the new handle is observed as Rc and keeps the payload live even when the original Arc leaves scope
- **AND** cloning and downgrading use that same control block without introducing Arc task authority on the local handle

#### Scenario: The last strong reference leaves scope

- **WHEN** the last strong handle is released and only weak handles remain
- **THEN** the next upgrade returns the existing empty value and the strong count remains zero
