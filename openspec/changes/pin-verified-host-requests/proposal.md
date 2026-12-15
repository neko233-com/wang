## Why

An owned Rust consumer of scalar Wang logic needs to finish requests
against the code that accepted them while newer requests use checked
replacement code. The serial verified session cannot publish while its
own VM is executing a named call.

## What Changes

- Add the separate `wang_host::open_verified_request_service` library entry
  for an explicit caller-trusted in-memory snapshot.
- Resolve durable checked service IDs at admission and consume each lease
  on its owner's thread, with an independent VM and a virtual request clock.
- Publish compatible immutable graphs for new admissions, return a passive
  old-generation retirement receipt, and refuse unsupported effects and state.

## Capabilities

- Modified: `hot-reload-modules`.
