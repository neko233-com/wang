## Why

The C embedder's existing package list is only stored. A host cannot apply the same independent package ceiling to its source, cold archive and hot update inputs.

## What Changes

- Activate the nonempty list only for checked initialization.
- Admit named packages only with identity grounded in this runtime's embedded registry and source bytes.
- Refuse unproven inputs before VM state or callbacks can change, keeping legacy and zero-count construction unchanged.

This role does not add general external-package provenance, builtin namespace grants, filesystem isolation or an ABI field.
