## Why

The packet example handles counted UTF-8 bytes. A tool importing the same text from explicitly ordered UTF-16 fields needs an exact representation for supplementary characters, zeros and signatures. A terminator-based wide-string API is not the contract for a sized field.

## What Changes

Add four explicit byte-field conversions to the existing Wang utf8 package. Validate all scalar boundaries and exact output size before returning a payload. Exercise them with the existing packet and retain the old stdout.

## Capabilities

### Modified Capabilities

- `stdlib-utf8`: strict transcoding in both directions for UTF-16LE and UTF-16BE.

## Impact

Only `crates/wang-core/stdlib/utf8.wang`, its `tests/utf8.test.wang`, `examples/utf8_packet.wang`, `docs/utf8.md`, `openspec/specs/stdlib-utf8/spec.md` and this change. No additional import, dependency, host operation, native API or change to existing consumers.
