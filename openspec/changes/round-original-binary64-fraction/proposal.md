## Why

Math.Round disagrees on input values immediately below half-integers. Windows native also loses negative zero or changes some values that were already integral.

## What changes

Compare the original binary64 fractional part, keep signed zero, and preserve the existing API, VM and native helper symbol.

## Capabilities

### Modified Capabilities

- `language-core`: define Math.Round on binary64 fractional and special values.

## Impact

The existing native Math.Round helper, golden tests and docs. No other Math, comparison, formatting, ABI or asset policy change.
