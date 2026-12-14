## Why

Wang interpreted a checked List literal as a runtime Array; its behavior and type name differed from List.New. Native returned empty type names even for statically concrete arrays and lists. Indexed access also chose sequence and buffer strategies separately in the backends.

## What Changes

- Use checked sequence construction and index-load plans for VM and Cranelift.
- Keep Array and List identity distinct for concrete checked values, without copying an existing alias on a typed VM read.
- Report canonical `array` and `list` names for concrete native reflection only. Keep erased and readonly alias labeling outside this slice.
- Preserve list/array initializer order and exactly once base/index evaluation.
