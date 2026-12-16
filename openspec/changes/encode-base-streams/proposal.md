## Why

Windows game-data and tooling consumers already have a bounded incremental
Base32/Base64 decoder, but encoding staged binary records still requires
reassembling an owned contiguous byte buffer. Canonical encoding itself
requires only one small quantum of carry.

## Scope

- Add incremental encoding to the existing pure Wang codecs, sharing the
  one-shot canonical emission code.
- Wire an actual binary record consumer to the new interface and preserve
  its output. No package registration, Rust builtin, AOT or parser change.
- Add tiny exact vectors and lifecycle/budget examples for later verification.
