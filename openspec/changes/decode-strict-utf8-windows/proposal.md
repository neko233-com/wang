## Why

A byte window may stop inside a Unicode scalar. Validator counts complete scalars but does not emit text, and csvstream correctly accepts only decoded strings. Decoding each storage block independently can lose a split character.

## What Changes

Add an incremental strict UTF-8 decoder for caller-owned raw byte windows. Admit bounded chunks, retain only incomplete bytes, and make recovery and terminal failure explicit.

## Capabilities

### Modified Capabilities
- `stdlib-utf8`: text delivery for split UTF-8 streams.

## Impact

Only utf8.wang, tests/utf8_stream.test.wang, docs/utf8.md and this module's OpenSpec. No changes to Validator, CSV, io, file primitives or the package registry. This does not recover bytes already converted through a lossy text read.
