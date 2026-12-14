# Windows x64 child-process evidence

NEKO233, detached baseline `c88fa22a2b3a3bfa560e41399b07e7e822b84abd`. Local MSVC Rust; the repo's freestanding runtime build script supplied the test assets. No runtime source, creation flags, GUI subsystem wiring or generated binary is part of this change.

- `cargo test --locked --offline -j 3 -p wang-cli --test windows_child_console -- --nocapture`: 1 passed. The probe is an actual PE32+ x64 Windows console program. One checked Wang source invokes it via `os.exec` / `Sys.Exec` in the VM and a newly self-linked default `bin-aot` image.
- On this host both children reported no console window handle, visibility false, and a console process-list count of 1. The process-list observation is why the test **does not** equate hidden startup with no console association. If a console window handle exists, the probe tests its visibility through Win32.
- The child observed NUL/EOF input, no console modes on the standard handles, and separate stdout and stderr pipes. Both parent runs preserved the separate captured fields, a nonzero child status of 23, the requested working directory, and empty, spaced, quoted, trailing-backslash and Unicode arguments.
- The Wang driver formatter and `openspec validate verify-win64-child-console --strict` passed. No timing observation of desktop flicker, GUI or BlackEngine startup coverage, full-suite repetition, or cross-platform run.
