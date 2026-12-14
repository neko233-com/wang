## Why

The BlackEngine Windows player fuses generated Wang C++ with its platform host. Replacing a removed command name is not enough: the host uses generated symbols and the compiler's private value representation. A read-only consumer probe can prove the existing Embed alternative before any changes to the other repository.

## What Changes

- Build the actual BlackEngine Windows entry and transitive sources into a VM source archive with the new Wang CLI.
- Exercise the real base-player ABI through an independently compiled Windows MSVC host that links only the published DLL.
- Document exact mappings and unresolved gameplay, snapshot, presentation and packaging contracts.

## Capabilities

### Modified Capabilities

- `interpreter`: require evidence for the limited Windows embedded consumer assertion.

## Impact

Only Wang tests and documentation. No headers, compiler or runtime behavior, generated C++, consumer repo writes, windowing, installs, or deployment.
