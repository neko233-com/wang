## Why

The Win64 ordinary resource store can already seal and verify one asset
across real stripe files via Rust. Operators need a narrow explicit CLI
without replacing V2 or routing ordinary discovery through a new format.

## What Changes

- Add `resource-striped-pack` for a bounded, ordered inline plan and an exported candidate pin.
- Add `resource-striped-read` for independent pin admission and all-or-nothing verified output.
- Provide a tiny local A/B fixture and cases for budget and second-stripe refusal.

## Scope

Windows x64 MSVC only. No new trust source, activation, V2 migration,
partition integration, large-dataset claim or platform sign-off.
