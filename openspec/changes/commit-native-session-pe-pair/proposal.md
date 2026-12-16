## Why

A native build session could replace the executable before discovering that the incumbent pack report could not be replaced. A failed response could leave the new executable with the old report.

## What Changes

- Reserve the actual plain report, validate its incumbent bytes, and treat the same-volume executable rename as the commit point.
- Restore the held original report after a proven precommit PE refusal. Do not attempt rollback after an uncertain outcome.
- Preserve ordinary builds, immutable generation publication, and the existing ABI2 archive report behavior.

## Non-goals

This is not crash atomicity, a lock-free concurrent reader protocol, or support for concurrent changes to the output directory.
