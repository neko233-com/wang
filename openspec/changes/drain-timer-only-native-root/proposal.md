## Why

A deadline-only root currently exits early in default self-linked Win64 builds. At the same clean Windows main commit, a source program submitting only an unjoined 900 ms deadline returned after 934 ms in the VM and 32 ms in the PE. The generated object referenced the timer submission but not the existing root drain.

## What Changes

- Include a bound deadline submission in the existing native root drain predicate. Retain the drain only when task work is emitted.
- Add focused Windows VM and fresh self-linked PE checks with the same ordinary Wang source and a no-task control object.
- No change to timer, scheduler ownership, Task retention, language APIs, hosted linking, or generated runtime assets.

## Capabilities

### Modified Capabilities

- async-await: preserve deadline-only task lifetime at Windows native root exit.