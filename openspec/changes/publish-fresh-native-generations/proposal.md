## Why

An ordinary native build writes the object and image before preparing the pack manifest. Release automation needs a complete new folder that is not visible as a successful generation until all three files exist.

## What Changes

- Publish explicit local Win64 self-linked Console/server or GUI/App generations to a fresh directory without replacement. The ordinary App route requires an explicit package directory.
- Retain the default compiler, legacy and checked rebuild output behavior.
