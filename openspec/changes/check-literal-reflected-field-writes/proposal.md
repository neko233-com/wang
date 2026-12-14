## Why

Ordinary typed class literals initialize all their declared fields, but `Reflect.FieldSet` used to erase the field type at the next write. An initialized integer field could accept a Boolean program value at check time, present that Boolean in the VM, and present zero in the Windows native executable. The same typed field needs one rule regardless of whether source uses direct assignment or a known reflected name.

## What changes

- Resolve a concrete, non-generic class and literal reflected field to its field declaration and slot.
- Apply normal contextual assignment to that field value and reject readonly writes before execution.
- Preserve false, no mutation, and operand effects for an absent literal field.

## Impact

Only the supported statically known `Reflect.FieldSet` route changes. No syntax, new reflection capability, dynamic-key or erased-receiver migration, hot format, C runtime, or ABI change. Unproven generic and foreign-pointer stores are not added to the checked route.
