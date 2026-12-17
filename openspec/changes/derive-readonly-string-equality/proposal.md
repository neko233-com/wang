## Why

Backend classes often store exact names and IDs as immutable text. Automatically deriving equality currently refuses even readonly text fields, forcing repetitive handwritten comparisons.

## What Changes

- Extend generated `@Equals` only to direct readonly string fields on already eligible Win64 native Server classes.
- Preserve existing handwritten precedence, ordinary bytewise string comparison, and all other derive and runtime mode boundaries.

## Capabilities

- Modified: `annotations-reflection`.
