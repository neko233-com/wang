## Why
Editing a 9.5 KiB Wang game source using string.Replace in the native Editor fixture failed. The freestanding implementation used fixed 4096-byte scratch storage, while hosted builds could grow after copying an unchanged gap.
## What Changes
Use a measured, single-result allocation in both Cranelift runtime branches; preserve non-overlapping replacement for nonempty needles.
## Capabilities
### Modified Capabilities
- `language-core`: cover long nonempty string replacements in AOT.
## Impact
Runtime types object, tests, AOT documentation only. No new public API.
