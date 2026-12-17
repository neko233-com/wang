## Why

A named Git checkout can contain independent Wang packages instead of only
one at repository root. Import and lock resolution must not confuse which
package actually owns the inputs.

## What Changes

- Admit explicitly named Git subdirectories from already installed exact
  checkouts without writing to or switching the checkout.
- Bind the new subdirectory field in lock v3 while leaving root-only locks
  on their established format.
- Verify a root and two member packages, including member declarations,
  through normal offline get and source loading.
