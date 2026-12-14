## Why

The existing Windows process paths request hidden child startup. Existing argument and pipe tests do not prove that a real console-subsystem child starts without a visible console window.

## What changes

Add a Windows x64 regression that compiles a repository-owned console probe and launches it through the same checked `os.exec` source in the VM and a fresh default Cranelift PE. The child reports its actual console state and standard handle types. No language, production runtime, ABI, or platform changes.
