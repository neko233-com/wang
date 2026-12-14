## Why

The checked legacy fallible closure uses a second raw statement walk and rejects unsupported calls that are structurally unreachable to the VM and Cranelift. The shared checked Body can remove these false proof edges without exposing new executed work. A write place is also distinct from its evaluated operands, especially for resumable restrictions.

## Scope

One checked statement/store visitor for legacy and resumable proof policies. Only legacy Fallible consumes the conservative executable prefix. Resumable continues full-body validation with its existing exact awaits, captures, write restrictions, and per-root call policy. No new scheduling, transfers, Call targets, source checks or public inspection format.
