## Why

Windows desktop consumers currently have to rewrite the PE subsystem after
a native `--mode app` build. The compiler should link the correct product
instead of requiring consumers to mutate their executables.

## What Changes

Explicit app mode selects the Windows GUI subsystem for native Windows x64
MSVC self-link and the explicit hosted MSVC lane. Default/server/test
outputs remain console executables. No runtime host, subsystem change on
other targets, or change to code generation is added.
