## Why

The VM fallback of `Reflect.FieldSet` looks up a class by display name. With two homonymous declarations it can both refuse a valid write and permit a readonly one, depending on table iteration.

## What Changes

- Resolve the VM receiver by its checked key, refuse unresolved classes and reuse the field-slot checks.
- Retain the existing false result for a missing member.

## Capabilities

### Modified Capabilities

- `annotations-reflection`: require the exact VM receiver identity for dynamic writes.

## Impact

Only VM field-write dispatch, tests and documentation. No new native feature, permissions, reflected constructor targets or public API.
