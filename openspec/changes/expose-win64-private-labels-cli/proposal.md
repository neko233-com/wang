## Why

Expose the existing standalone Win64 COFF private-label policy in the CLI without silently changing mode, linker, ABI or runtime route.

## What Changes

- Add default-off ordinary standalone local Win64 MSVC opt-in to build-bin, preserving server/console and app/GUI.
- Refuse incompatible requests before writing build outputs.
- Reuse the existing standalone AOT API; no code generation or ABI changes.
- Retain basic pack metadata, without optional retention reports or maps.
