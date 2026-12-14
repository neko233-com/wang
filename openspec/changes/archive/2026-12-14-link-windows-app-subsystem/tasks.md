## Implementation

- [x] Thread the subsystem from the two native CLI entry points.
- [x] Write GUI PE directly and keep the correct hosted CRT entry point.
- [x] Keep the default console path and object cache format unchanged.

## Verification

- [x] Verify emitted PE bytes and hidden startup in both Windows linkers.
- [x] Try direct local builds of the Hub and Editor without running them.
