## Why

The explicit Rust native archive owner checks every ABI2 image, but drops the checked package's capability ceiling before loading it or offering a preserving replacement. A valid successor can therefore advertise more authority than the installed generation.

## What Changes

Carry the baked capability ceiling into both cold owner paths and each watched successor. Reuse the checked VM archive transaction to publish code and a same-or-narrower ceiling together, or refuse a widening before initialization without changing the live owner.

## Capabilities

### Modified Capabilities

- `module-gating`: honor owned Rust ABI2 archive ceilings across checked VM installation and replacement.

## Impact

The legacy C host entry points, raw checked-project load path, ordinary CLI policy, archive format, host target checks, and worker ownership mechanisms remain unchanged.
