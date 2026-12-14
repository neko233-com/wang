## Why

The VM rejected trailing content and overflow. The rebuilt Windows
native compiler printed 12 and 2147483648 for a trailing-text method
call and a ParseI32 overflow, and exited successfully.

## What changes

Select the resolved signed width in both execution paths. Validate the
entire trimmed decimal and exact signed limits in native runtime code.
Keep float parsing and task-failure admission unchanged.

## Capabilities

Modified: language-core.
