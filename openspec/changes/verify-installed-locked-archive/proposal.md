## Why

A release tool can verify ordinary archive bytes from local path packages today, but cannot check an already-installed locked dependency graph. It must not turn verification into package restore or candidate execution.

## What Changes

- Add the explicit `verify-lib --installed-lock` source mode. Its plain archives, reports and status codes remain unchanged.
- Resolve only already-installed clean locked Git packages and authenticate the actual consumed inputs. Keep the default local-only route.

## Impact

- Affects the source verifier and its CLI option only. No permission change to regular build, archive load, lifecycle hooks or the stable identity commands.
