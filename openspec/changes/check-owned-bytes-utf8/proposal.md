## Why

The Windows test-plan tool reads bounded inventory files, but throughput at
the admitted limit is dominated by an interpreted per-byte UTF-8 check. The
existing string conversion traps on malformed bytes; it cannot supply the
tool's ordinary InvalidUtf8 result without a separate validity check.

## What changes

Add a strict read-only status check to the existing Bytes capability. The
tool tests that status before calling the unchanged strict string conversion.
No JSON carrier, public C ABI, view, or new exception model is introduced.
