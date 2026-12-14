## Decisions

- Reuse the existing typed native text renderer rather than adding a separate display table.
- Evaluate supported operands once and avoid interpreting an unsupported i64 carrier as a source integer.
- Retain the checked native no-fallback contract and VM-specific display behavior. A previously accepted opaque native program may now be rejected rather than display a nondeterministic handle.
