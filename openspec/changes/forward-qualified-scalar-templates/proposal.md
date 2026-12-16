## Why

Plain checked generic templates already preserve ordered, declaration-specific slots in concrete clones. They cannot currently forward to an equally checked plain helper, even when a direct call supplies an exact symbolic mapping.

## What Changes

- Admit one direct same-module return edge across admitted plain free templates, preserving slot provenance including permutations and repeated inputs.
- Keep marked composition, graph limits and unsupported dispatch unchanged.

## Impact

- Affected specs: type-system-generics.
- Affected code: the checked specialization certificate and existing concrete call generation.
