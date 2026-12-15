## Why

A developer keeping a previous ordinary library for rollback cannot tell whether the current project still produces the same bytes. Building over it destroys the evidence and can invoke hooks or resolve Git. Stable symbol verification answers a different question and requires an opt-in archive with identity metadata.

## What Changes

- Add `wang verify-lib ARCHIVE --source PROJECT` for exact reproduction with ordinary local, path and embedded inputs.
- Distinguish match, difference and inability to verify. Expose a compact versioned comparison with both digests, the first differing byte and the freshly checked source digests.
- Keep the candidate opaque and leave both package files and all normal build/run paths untouched.

## Capabilities

### Modified Capabilities

- `wanglib-packaging`: local read-only byte comparison for the ordinary archive encoder.

## Impact

The Rust compiler supplies the same project, graph, policy, target and encoder to the new query. No format, ABI, runtime, Git cache, Cargo dependency or execution change. Wang tools can consume JSON without implementing a second parser or importing candidate code.
