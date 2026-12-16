## Why

Ordinary locked package checks previously started a Git child for every tree lookup and every blob, including repeated identical blobs in one load.

## What Changes

- Batch closed exact config and authored sibling-file lookups, with bounded arguments and rows.
- Reuse only bounded canonical Git blobs within a single selected checkout and load.
- Keep actual disk reads, exact byte comparison, Windows text rendering, and raw watch evidence unchanged.
