## Context

A function owns its unwind row by a reverse edge. A direct relocation to an unwind table may use a nonzero addend and needs all original rows. A symbol definition alone is not an address-taken root in this closed-input linker.

## Decisions

Represent eligible records separately while the graph converges. Owner edges visit one record and follow only its relocations. Ordinary references target the original section; even a late edge can upgrade it to a whole live table. Never split a table in an associative group. After marking, replace unaddressed contributions with input-ordered records, keeping original object indices and appending new rows deterministically. Count each input byte exactly once. Do not alter the PE writer's final address sort.

## Boundaries

Evidence is for the Windows default self-link path with controlled COFF inputs. Other linkers, hosted overrides, total executable savings and runtime performance are not inferred. The fixture is read as a PE image, not launched.
