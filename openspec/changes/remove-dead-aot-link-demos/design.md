## Routing invariant

The only production caller of the in-tree linker already requires an
ordinary Windows x86-64 native, non-cross build with no launched hosted
override. Keep the dispatch and return value at that boundary unchanged.
Inside the private linker accept only that target architecture and OS, and
remove the Linux stub branch and unused demo writers. There is no fallback.

Linux and macOS still flow from the checked project to Cranelift object
emission and platform toolchain linking. Tests examine actual relocatable
code, relocations, and a referenced hosted runtime symbol rather than
constructing an unrelated executable header. Full execution of either target
requires the existing platform gate.
