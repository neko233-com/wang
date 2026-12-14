## Why

Migrating hot class fields by spelling silently loses a renamed field. It also cannot prevent reuse of retired field identities when a VM currently has no instances of the class.

## What Changes

- Opt in nongeneric classes to a stable schema ID, version, numeric field IDs and explicit field tombstones.
- Validate declarations during ordinary checking and transitions before evaluating candidate initializers.
- Migrate live objects by field ID in the existing transactional VM snapshot.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: explicit versioned field identity for opted-in classes.

## Impact

No grammar, native ABI, archive format, or disk persistence changes. Unannotated classes keep name-based migration. Class/dependency-path renames, field type converters and device validation are out of scope.
