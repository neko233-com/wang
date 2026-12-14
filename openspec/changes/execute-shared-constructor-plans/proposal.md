## Why

The VM and native value structs evaluate constructor arguments in declaration order. Native class literals evaluated them in the order written, allowing two backends to print different output for the same valid program.

## What Changes

- Share a checked declaration-order constructor plan for classes and value structs.
- Keep class references, value copying and actual native layout unchanged. The only observable change is native class side-effect order.
- Cover reordered fields, numeric and boolean fields, and invalid constructor names and counts.
