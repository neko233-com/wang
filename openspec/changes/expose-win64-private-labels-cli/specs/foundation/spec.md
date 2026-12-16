## ADDED Requirements

### Requirement: The CLI private-label option is a bounded ordinary Win64 opt-in

The CLI SHALL leave default builds unchanged. The explicit `--private-symbols` option SHALL use the ordinary standalone local Win64 MSVC COFF policy with `--no-plugins` and the default self-linker. It SHALL preserve the selected subsystem, the ordinary native startup and public ABI, and basic pack metadata without publishing a retention report or symbol map. No VM, watched build, alternate bundled runtime (BRT), specialized release or target route becomes eligible.

#### Scenario: A local console owner opts in

- **WHEN** a caller sets `--private-symbols --no-plugins --mode server` for an ordinary local Win64 native build
- **THEN** the CLI uses the native private-label API, emits a Windows console PE and records `server` in the native pack identity

#### Scenario: A local GUI application opts in

- **WHEN** a caller sets `--private-symbols --no-plugins --mode app` for an ordinary local Win64 native build
- **THEN** the CLI emits a Windows GUI PE and records `app` in the native pack identity, preserving the ordinary GUI entry, imports and exports with only eligible non-public local COFF labels renamed

#### Scenario: An unsupported build is requested

- **WHEN** plugins are not explicitly disabled, or the request selects a non-native backend, runtime bundle, cross target, linker or relocation override, watched route, build hook, fast compile override, incremental cache, session, publication, pruning or detailed retention
- **THEN** the CLI rejects the request without switching modes or writing artifacts
