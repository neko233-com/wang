## Decisions

- Resolve the nominal type with the checker result, not a source identifier. Pair field expressions with their declared index and type once in the common plan. Iterate in declaration order.
- Class and value allocation/packing remain backend-specific. Native value struct offset and width continue to come from the existing layout contract; no binary format or runtime ABI changes.
- Native retention scans the same initializer operands. Reflection/default construction does not use source initializers and is unchanged.

## Compatibility

Class code that accidentally relied on native spelling-order effects now follows the existing interpreter behavior. Use an explicit local sequence before construction if another effect order is required. The typed constructor does not widen accepted layouts.
