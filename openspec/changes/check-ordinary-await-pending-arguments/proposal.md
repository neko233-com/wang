## Why

An ordinary Join inside a direct call can leave earlier evaluated arguments
alive outside the lexical frame. A raw byte view hidden in one of these
actual values did not pass through the existing frame check.

## What Changes

- On Windows x64 MSVC, extend the bounded VM check to the real argument prefix of
  a checked ordinary Wang free call that is the entire local initializer,
  expression statement, or return value.
- Preserve one-shot left-to-right evaluation, existing task ownership and
  same-stack await. Do not scan other frames or the heap.
- This is not general compound-suspension coverage or native parity. Native
  untagged aggregate/ownership representations need a separate checked gate.

## Capabilities

### Modified Capabilities

- `async-await`: Include exact unfinished direct call arguments in VM ordinary Join admission.

## Impact

Shared checked statement lowering and Windows VM direct-call evaluation.
Task transport, worker scheduling, parked delivery and other executors are unchanged.
