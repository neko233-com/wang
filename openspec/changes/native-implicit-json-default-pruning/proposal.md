## Why

An ordinary native global default or reflected class field can allocate a JSON
root without an explicit `Json.*` call. This bypasses the existing opt-in
native pruning check and can keep code and initialization that the caller
explicitly chose to omit. The PE report also misses the exact ordered-atomic
runtime entry when categorizing retained sync code.

## What Changes

- Refuse a reachable implicit JSON default when native pruning explicitly
  excludes JSON. Keep manifest/profile behavior and VM behavior unchanged.
- Include the actual retained ordered-atomic bridge in the existing sync label.
- Check comparable small ordinary Win64 GUI products and initialization.
