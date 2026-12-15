## Why

The current cold scan has a straight-line mutable dispatch witness, but a safe computed field, argument or earlier constant-returning helper ends that witness. Neither a receiver selected by name nor independently guessed Boolean facts can decide whether the resulting reader is reachable.

## What Changes

- Add a bounded constructive prefix proof over checked ordinary calls and Body/Expr, keeping the exact nominal receiver and known Boolean in the same state.
- Follow actual operands and stack/branch edges, publish only proven normal root states, and use the same existing premature-read diagnostic on a proved path.
- Leave unknown-call acceptance, runtime, ABI and syntax unchanged.

## Capabilities

### Modified Capabilities
- `language-core`: root-relative cold initialization proofs for a small closed synchronous subclass.

## Impact

This is supplemental checker evidence, not a second execution backend, general constant folding, erased effect inference or the full nullability contract.
