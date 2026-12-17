## ADDED Requirements

### Requirement: Checked cold Server JoinAll on the Windows stock CLI

The Windows x64 MSVC stock one-shot CLI MUST accept an ordinary canonical
single-source ABI 2 Server archive with the exact checked first two
original immutable int32 launches and one ordered JoinAll binding in
main. It MUST recheck the verified bytes and effective Task capability
and MUST NOT grant this path to ordinary archive openers, hosted
execution or native compilation.

#### Scenario: Cold ordered results without loose source

- **WHEN** a checked stock Server archive is opened by the one-shot CLI
- **THEN** it uses the two original checked workers and exposes exactly the ordered retired results, with no loose sources or wire extension

#### Scenario: Denied input or original worker failure

- **WHEN** input cannot prove original binding order or Task permission, or an admitted worker produces a hard failure
- **THEN** invalid packing preserves old outputs and runtime hard failure publishes no partial result
- **AND** runtime closes the original worker domain or uses the stock CLI's non-returning terminal when retirement cannot be established
