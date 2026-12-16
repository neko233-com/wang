## Why

A nominal `Task` publishes status only. Direct async calls can return a value synchronously, but detached or status-only launches cannot erase that declared result. The fixed-width terminal cell now provides the foundation for checked scheduling and typed observation.

## What Changes

- Keep legacy `Task` and Boolean `Join` unchanged. Admit one explicit `Task<int32>` launch binding and one `await` result binding through the existing syntax.
- Limit the first implementation to Windows x64 MSVC, one fresh source CLI VM, a global-free direct `main`, and one checked finite worker. No other task producers mix into this root.
- Refuse typed tasks for archive, native/AOT, embed, watch/hot and untagged project entry before execution. General `Task<T>`, continuations that await from workers, and native/cold typed transport are not part of this change.
