## Why

An ordinary native build writes the object and image before preparing the pack manifest. Release automation needs a complete new folder that is not visible as a successful generation until all three files exist.

## What Changes

- Add a new, explicit local Win64 self-linked server publication route that commits a fresh output directory without replacement.
- Retain the default compiler, legacy and checked rebuild output behavior.
