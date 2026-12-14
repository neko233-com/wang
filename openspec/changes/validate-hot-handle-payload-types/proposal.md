## Why

VM hot migration can retain a reference handle solely by its runtime tag. That tag distinguishes local, shared and weak ownership, not the checked type of the referent. Changing the declared payload can therefore skip the new initializer without converting the old object.

## What Changes

Require the old and new checked handle types to match before preserving an Rc, Arc or Weak. Report incompatible slots during ordinary migration preflight, never by exercising a new method body against an old payload. Keep scalar migration and same-type ownership behavior intact.

## Capabilities

### Modified Capabilities
- `hot-reload-modules`: retained handles are invariant, not numerically convertible values.

## Impact

In-process VM hot loads only. Source types, cold loading, wire and native ABIs are unchanged. Programs that changed the payload of a retained handle must reinitialize it instead of reinterpreting the old handle.
