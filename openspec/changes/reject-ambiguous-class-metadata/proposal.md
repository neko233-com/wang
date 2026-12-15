## Why

Class metadata currently depends on which matching class appears first in the checked catalog. Distinct declarations can share a short name and carry different annotations. A kind or annotation query must not make that name an identity.

## What Changes

- **Breaking**: reject an ambiguous class target in `Reflect.Kind`, `Reflect.Annotations`, `Reflect.Has` and `Reflect.Get`. Preserve unique and missing queries, explicit function/global selection and the scope of checked keys.
- Check literals at their source span. Resolve computed names after evaluating all arguments once. Retain the conflicting classes as dependencies before pruning.
- Add checker, projection and native lowering controls and a healthy three-module Wang consumer.

## Capabilities

### Modified Capabilities

- `annotations-reflection`: define uniqueness in the class namespace before examining declaration metadata.

## Impact

Core checker, metadata readers, VM and native projection. No new syntax, runtime helper, object asset, public layout, archive format, or export of stable type keys. The change does not redefine field operations, duplicate function or global resolution, or general type erasure.
