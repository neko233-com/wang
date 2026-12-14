## Design

Use a tiny Rust Win32 probe whose PE header is independently verified to be x64 and console subsystem. It uses GetConsoleWindow and IsWindowVisible to reject a visible console window. It separately records the console process-list count; Windows may associate a private headless console with the child. It also checks for separate stdout/stderr pipes, NUL/EOF stdin, exact argv, and the requested child working directory. The parent asserts captured streams and nonzero child exit status; no child uses network, shell scripts, third-party programs, or other repositories. The fixture compiler and the Wang parent processes start hidden, with bounded waits and an exclusive scratch path.

The regression only supports the Windows x64 MSVC host. It observes child console state, not desktop visibility/flicker or unrelated Wang GUI/BlackEngine startup.
