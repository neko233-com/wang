## Why

The existing Embed ABI receives sized strings, byte buffers and call
argument arrays. Checking only nullness before constructing some Rust slices
does not establish representable bounds or alignment.

## What Changes

- Preflight the extent and alignment of sized names, archive bytes, arguments and string values before slice
  formation. Retain existing status codes and zero/null conventions.
- Preserve NUL-terminated names and explicitly counted UTF-8 including NUL.
- Do not infer accessibility or lifetime from an address; backing storage
  remains the caller's obligation.

## Impact

- Affected specs: embed-value-handles.
- Affected code: the C Embed library's sized input conversion.
