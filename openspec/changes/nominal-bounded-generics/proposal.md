## Why
A game-system helper cannot currently accept several concrete classes through a
declared compile-time interface requirement. Unconstrained scalar templates and
ordinary interface dispatch do not provide that contract.

## What Changes
- Add one inferred nominal interface bound to an ordinary synchronous free
  function and compile separately for each exact implementing class.
- Check the original body against the interface even if there are no callers.
  Invoke checked concrete methods directly, without an erased path or a new
  runtime representation.
- Reuse the direct-call instance limit and reject non-admitted shapes explicitly.

## Impact
A new previously invalid syntax in language-core; the type-cache and ordinary
ABI 2 continue to recover a checked program from the captured source. No
generic class, async, host/FFI or stable binary ABI is added.
