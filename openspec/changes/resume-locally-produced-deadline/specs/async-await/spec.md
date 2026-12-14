## ADDED Requirements

### Requirement: Checked start of one locally produced deadline
A supported Windows continuation launched through the checked resumable entry
MUST execute its start once before producing one local deadline from a checked
int32 operand. It MUST suspend through the existing Task ready queue and release
its worker while pending. The locally produced deadline MUST belong to the
continuation's own scheduler and scope; its limited local binding MUST NOT escape.

#### Scenario: Game loop continues while the deadline is pending
- **WHEN** a checked worker starts, produces its single bounded deadline and awaits its local Task while a game caller presents frames
- **THEN** the worker does not occupy a running thread while waiting
- **AND** the recorded result resumes only the checked await without evaluating the producer twice

#### Scenario: Parent cancels during the wait
- **WHEN** the scope is cancelled before the start, while the deadline is pending or before wake delivery
- **THEN** later work is suppressed and the admitted frame and deadline use the existing cleanup and drain paths

#### Scenario: Unsupported execution path
- **WHEN** the new producer is unproved, its local handle escapes, or its worker is called through an ordinary blocking entry
- **THEN** execution is rejected and does not silently fall back to synchronous await
