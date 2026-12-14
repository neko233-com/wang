## Why

F1 / B02 needs a shared numeric boundary that can observe binary64 signed zeros and subnormals without decimal formatting or a lossy cast.

## What Changes

- Add typed Float64 Math bitcasts with no new syntax, host ABI or runtime dependency.
- Define exact numeric words and a canonical NaN, with Windows VM and default PE parity.
