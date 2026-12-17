## Why

The Windows x64 interpreter rejects both checked floating-point DLL widths
before binding, even when the same ordinary program is already admitted by
the native positional ABI adapter. A plugin with one float input or output
should not require native compilation to run on this Windows host.

## What Changes

Admit typed `float32` and `float64` parameters and results for the existing
zero- or one-argument VM DLL boundary on Windows x64 MSVC. Keep the integer
and pointer paths unchanged. There is no change to source syntax, static
binding, raw pointer calls, callbacks, variadics, other platforms or the
native adapter.

## Capabilities

- Modify `ffi-dllimport` only.
