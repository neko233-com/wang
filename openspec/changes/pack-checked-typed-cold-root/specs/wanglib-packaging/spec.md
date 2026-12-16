## ADDED Requirements

### Requirement: WC1 Dedicated cold archive framing

A checked typed cold server archive MUST use framing bytes `WANGLIB\x02`, format tag `wanglib/2` and ABI 2. Its complete canonical encoding MUST be at most 1 MiB and contain exactly one normalized `.wang` entry, no additional source, no import syntax or links, and no globals. Its canonical compact JSON MUST round-trip exactly using the declared schema.

#### Scenario: Other consumers cannot reinterpret the new framing

- **GIVEN** bytes using the dedicated typed cold framing
- **WHEN** an ordinary reader, watcher, plug-in, embedder, native or mobile route attempts admission
- **THEN** it rejects the image without ordinary fallback; ordinary `WANGLIB\x01` behaviour is unchanged

### Requirement: WC2 Local policy and actual checked source

The verifier MUST read the typed image from one held file with a byte limit, and reparse the supplied entry without filesystem imports. It MUST apply the intersection of the stock ceiling `Assert`, `Io`, `Task` and the baked effective policy, enforcing denies. The exact sorted, distinct required capabilities MUST equal those recomputed from the checked program. Serialized metadata MUST NOT grant capability.

#### Scenario: Misleading metadata does not enable execution

- **GIVEN** an input that declares extra, missing or noncanonical capabilities, or whose policy denies a capability used by its actual source
- **WHEN** the dedicated verifier checks the image
- **THEN** it rejects the input before any Wang effects; unsigned bytes provide no publisher authentication

### Requirement: WC3 Origin-bound execution and publication

Only stock Win64 MSVC non-watch text/JSON `run` MAY execute a verified packet. It MUST prove the same checked typed root before load or effects and MUST reject profile overrides and other execution routes. Only explicit non-provenance server `build-lib` MAY pack it; it MUST reverify the exact output and effective policy from actual checked source before atomic publication.

#### Scenario: The original source path is not needed at run time

- **GIVEN** a typed archive published through the existing archive/report path and no original source on disk
- **WHEN** the qualified CLI opens and runs the archive without watching or overriding policy
- **THEN** it proves the same global-free, direct typed launch/await root from the held image; it never falls back to ordinary, hot or native execution, and a refused or failed result is not a typed value
