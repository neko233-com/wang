## Why

The interpreter reports the first malformed UTF-8 sequence's byte offset. Windows Cranelift already rejects the same sequences, but the standalone diagnostic omits the position required by B5.

## What Changes

Return the existing strict validator's failing sequence start and render it only for the byte/view-to-string operation; leave the selector and other consumers unchanged.

## Capabilities

### Modified Capabilities

- `stdlib-bytes`: checked strict conversion reports the same window-relative byte position.

## Impact

Native byte-runtime conversion diagnostic, focused Windows CLI test, and bytes documentation. No Unicode tables, file reading, binary transport or ABI changes.
