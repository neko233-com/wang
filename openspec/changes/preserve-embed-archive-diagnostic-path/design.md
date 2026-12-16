## Decision

Use a typed archive-open error internally for either checked source diagnostics or an unlocated archive error. Legacy string-returning archive helpers render the checked diagnostics using the same renderer and return untouched archive text. Embed uses its existing checked-source reporter for the structured variant and its existing unlocated reporter for the other variant. Neither branch reaches candidate initialization or publication.

The fixture uses exact checked source encoded into ABI2, changes only one member expression to trigger a located type-check failure, and separately changes only the archive target to an invalid metadata value. Both paths use the same cold and hot C buffer entry points for open and restricted checked Embed engines.
