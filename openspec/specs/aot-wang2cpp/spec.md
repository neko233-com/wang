# Retired Wang C++ exporter

## Purpose

Track the deliberate breaking change from source export to direct native compilation. Historical change records are not a supported CLI contract.

## Requirements

### Requirement: No generated C++ path
The CLI MUST compile native programs directly via Cranelift, never emit C++ or silently substitute a VM bundle. The standalone build-bin command retains its explicitly selectable bundle policy.

#### Scenario: Old export invocation
- **WHEN** a caller requests build-cpp or build --emit-cpp
- **THEN** argument parsing fails and no output is produced.
