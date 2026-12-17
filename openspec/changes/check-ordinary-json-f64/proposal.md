## Why

Ordinary native `Json.AsF64(j)` and `j.AsF64()` use a raw slot decoder.
That decoder can silently read a JSON string or null as zero and a Boolean
as zero or one, unlike the checked VM and the ordinary JSON specification.

## What Changes

Route ordinary native f64 conversion through a checked decoder. Keep exact
numeric values and handle the existing proven float text domain. Refuse
unsupported valid decimal text instead of returning an unverified number.
B02 and general decimal rounding parity remain open.

## Capabilities

- Update ordinary `stdlib-serialization`; no change to `Json.Order`, raw
  accessors, the VM's complete text parser or the legacy String float caster.
