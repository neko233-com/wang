## Why

The terminal VM worker barrier proved real OS-thread completion but was
not reachable through a native-plugin archive host. Provide a narrow
Rust owner role that uses the real once/watcher lifecycle without
changing the behavior of existing C entry points or authorizing DLL
unload.

## What Changes

- Add an explicit Rust `wang_host::run_owned_archive` path for a
  caller-trusted native-plugin archive.
- Reject cold Wang worker starts in that role only so a subsequent
  initialization or watcher startup failure cannot strand an admitted
  worker waiting for main.
- Preserve first diagnostics, join the real watcher when present, and
  report the existing VM-owned worker accounting before returning.

## Capabilities

- Modified: `hot-reload-modules`.