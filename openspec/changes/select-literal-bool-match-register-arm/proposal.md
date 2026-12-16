## Why

The shared scalar register graph currently tries to lower impossible arms of a checked Boolean match. In an otherwise supported native loop, an unselected call or division can force structured fallback even though execution can never reach it.

## What Changes

- Select the first provably matching result in a small checked match with a literal Boolean subject.
- Preserve the full checked expression path for any eligible unknown guard.
- Preserve ordinary source checking and structured behavior.

## Impact

- Affected specs: language-core.
- Affected code: checked scalar match projection and register lowering only.
