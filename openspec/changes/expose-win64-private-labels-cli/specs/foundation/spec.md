## ADDED Requirements

### Requirement: The CLI private-label option is a bounded Win64 console opt-in

The CLI SHALL leave ordinary builds unchanged. The explicit private-symbols option SHALL use the existing ordinary standalone local Win64 MSVC console/server COFF policy only, with plugins disabled and no alternate linker, cross target, fallback, hook, session, cache, publication or pruning. It SHALL reject conflicting modes before creating build output and preserve basic pack metadata without publishing a retention report or map.

#### Scenario: A local console owner opts in

- **WHEN** a caller sets --private-symbols together with --no-plugins for an ordinary local Win64 console build
- **THEN** the CLI dispatches the native private-label API and emits standard pack identity, preserving the public ABI

#### Scenario: An unsupported build is requested

- **WHEN** a caller combines the option with GUI App mode, a VM or linker override, a cross target, a build hook, cache, session, publication, pruning or a detailed retention report
- **THEN** it rejects the request without switching modes or writing artifacts
