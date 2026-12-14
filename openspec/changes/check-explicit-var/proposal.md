## Why

Ordinary calls currently pass class identity without a way to ask the
language to guarantee temporary, exclusive mutation. The explicit syntax
should have real static and backend behavior, without changing old sources.

## What changes

- Add a bounded parameter-only `var` modifier for concrete shallow classes.
- Check the caller's uniqueness and callee's no-escape contract during ordinary
  checking, then mutate the same class handle without transferring it.
- Keep the function callable only by checked direct Wang calls.

## Impact

F2 owns the parameter/call metadata and the existing ownership proof.
The VM and Cranelift keep the current value ABI; no runtime object layout,
new runtime symbol, parser index flow or task-resumption change.
