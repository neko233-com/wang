# Windows evidence: private C02 IOCP foundation

Stable parent: [0fe210b](https://github.com/neko233-com/wang/commit/0fe210b174c95c4f2b4fdd22a066533a00cc4c80), tested on NEKO233 x64 with MSVC. Reproduce with the local Windows toolchain:

    pwsh -NoProfile -File scripts/verify-main.ps1 -Jobs 5 -Stable
    pwsh -NoProfile -File scripts/verify-windows-private-local-io.ps1

The standard gate matched 56,372 runnable VM/default-native case identities, with four expected VM skips, zero failure/unsupported, and the real C and .NET probes. The separate private fixture proved pending kernel reads, accepted cancellation and no duplicate terminal result; a successful late byte was not published after an accepted cancel. The fresh private PE emitted 400/401/402/403, changed the same idle thread inventory from 2 to 3 to 2, and restored the handle count. The rebuilt production FS COFF matched its existing SHA-256; the private fixture does not enter production linkage.

This evidence does not cover a public Wang endpoint, portable asynchronous I/O, or any other OS. The later dual-acknowledgement refinement has its own evidence.
