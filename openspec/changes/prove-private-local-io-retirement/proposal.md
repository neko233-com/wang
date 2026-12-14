## Why

The first isolated Windows IOCP probe blocked only its fixture controller during writes. It did not prove ownership of a submitted write or a recoverable broken completion port. A bounded public endpoint cannot use that controller path.

## What Changes

- Extend the private one-byte transport to independently owned read and write requests issued by the same reactor. Issuing these reads from the native caller in the dual-event design reproducibly produced 31 unsolicited kernel aborts as the scoped caller returned. The producer now queues bounded operations; the persistent reactor alone submits them.
- Bound unsignalled lifetime using monotonic deadlines on that reactor; unify normal, cancelled, timed-out and fault retirement.
- Verify both acknowledgement orders, exactly-once offer/terminal retirement, and draining owned requests after the completion port is deliberately made unavailable.
- Keep the private tests out of production artifacts and leave all Wang APIs, hosted and other targets unchanged.

## Capabilities

### Modified Capabilities

- async-await: strengthen the private Windows I/O proof before any checked language activation.