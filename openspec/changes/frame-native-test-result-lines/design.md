## Context

String, number and boolean printers can leave a partial line open. This also happens on checked early exits. Searching for a status substring would weaken native result validation. A bare extra newline would be indistinguishable from the user's own blank line on previous binaries.

## Goals / Non-Goals

Separate test output from each terminal status without tracking mutable stdout state or changing ordinary print functions. Framing is not authentication; full extra result rows remain errors. No global change to printing or task scheduling.

## Decisions

Use the same test-only prefix in freestanding and hosted `wang_test_run`: ASCII RS (0x1e), `wang-test/1`, LF, then the original `test ` prefix. Both success and failure take this path. The CLI first checks the original stream using the unchanged whole-row rule. When displaying verified output it removes only one such delimiter immediately before each status, accepting LF or CRLF framing. It adds LF only if user output would otherwise join the status. A plain complete status without framing is still accepted.

## Risks / Trade-offs

Consumers of raw generated test binaries see the private delimiter. User text that exactly duplicates the reserved delimiter immediately before an unframed legacy status cannot be distinguished. Concurrent output interleaving is outside this fix. Refresh the tracked freestanding COFF with the existing build script; do not commit local auxiliary objects.
