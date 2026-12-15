## Why

The workspace runner already separates ownership of nested packages. Local editors and tools need the same test catalog without invoking hooks or inferring test declarations from text.

## What Changes

- Add explicit workspace test listing with a distinct versioned JSON document.
- Use the existing member selector and checked reflection, with only local and embedded dependencies admitted.
- Keep single-project listing and execution untouched.
