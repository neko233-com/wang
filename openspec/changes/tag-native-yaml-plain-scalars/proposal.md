## Why

[The tour](../../../examples/Tour.wang) reads a configuration containing `engine: wang` and `hot: true`, but inspects only the text. A flag or count from the same native mapping was stored as a raw integer. The ordinary JSON readers require tagged values, including for false and zero. Length and initial-letter checks also changed ordinary names into flags.

## What Changes

- Use the existing JSON booleans and checked signed integers for fully recognized plain scalars. Preserve identifiers and the separate quoted reader.
- Fail conversion when a complete decimal cannot be stored exactly. Make wide-integer allocation failure explicit rather than returning a successful null number.
- Add a healthy single-document consumer, a fixed oracle and the Windows scope of the existing VM-led contract.

## Capabilities

### Modified Capabilities

- `stdlib-serialization`: ordinary JSON access after reading a flat YAML mapping.

## Impact

Only the native runtime's scalar producer and shared numeric success guard change. No new slot, API, ABI, dependency, checker or VM behavior. An unquoted decimal beyond signed 64 bits is not a portable identifier; quote it to carry exact text.
