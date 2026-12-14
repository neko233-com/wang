## Why

For distinct checked arrays or Lists with equal items, the VM compares the contents but the Cranelift PE compares the handles. The same defect changes not-equal and prevents equal floating-element signed zeros from matching.

## Scope

Use one typed equality plan for the exact same concrete Array or List type with bool, integer, nominal enum, float or string elements. Keep the VM's existing equality semantics and execute them in native code with the current sequence storage and getters. No new C runtime or ABI. No broader claim for erased, read-only, nested or other container/object equality.
