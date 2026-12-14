## ADDED Requirements

### Requirement: Native target discovery shares the AOT configuration [implemented]

The CLI and Cranelift MUST share native aliases for Windows, macOS, Linux, iOS, and Android. Console is reserved without an SDK or alias; Wasm remains separate. Read-only `wang targets --json` MUST report `wang-targets/1` and configuration, not run or validate tools or disclose environment values.

#### Scenario: Inspect native scope

- **WHEN** a developer reads the native target catalog
- **THEN** console is reserved and neither console nor Wasm appears in the native table

### Requirement: Native tooling uses a single compiler selector [implemented]

Cross linking MUST select nonempty `TARGET_CC`, then nonempty `CC_<canonical_triple>`, otherwise `cc`. A local Windows x64 MSVC build MUST default to in-tree PE unless the explicit hosted override is set. Discovery MUST report the same selection without running it.

#### Scenario: Describe a configured cross tool without executing it

- **WHEN** a Windows host has dummy nonempty values for global and target-specific cross compiler settings and runs `wang targets --json`
- **THEN** the Android row reports only the winning variable name `TARGET_CC`, lists the NDK as an SDK expectation, and neither runs nor prints the dummy compiler
- **AND** a default local x64 MSVC host shows the in-tree PE path; the native catalog contains no console or Wasm row
