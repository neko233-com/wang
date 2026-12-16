## Why

The editor knew where an interface was declared, but navigating from an implementation clause or from a prototype's type annotation returned no symbol.

## What Changes

Index only exact same-buffer type tokens in these headers. Do not extend cross-file lookup, method dispatch navigation, rename permissions or compilation semantics.
