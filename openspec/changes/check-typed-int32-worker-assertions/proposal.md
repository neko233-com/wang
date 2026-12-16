## Why

The finite Int32 worker can report a checked failure, but its only admitted assertion today always fails. A small signed comparison lets the same one-shot task reject invalid captures without changing its execution or ownership model.

## What Changes

- Permit one existing Assert condition against a signed Int32 literal and the immutable worker parameter, in either operand order.
- Keep the existing two-statement bound, pure checked result, root grant, failure diagnostics and execution restrictions. No deadline, arbitrary calls, broader typed tasks or new runtime dependency.

## Impact

Shared typed-leaf proof, exact checker/VM tests, and standalone Win64 MSVC no-plugin PE cases. No ordinary task behavior, public syntax, private deadline code, or C runtime object changes.
