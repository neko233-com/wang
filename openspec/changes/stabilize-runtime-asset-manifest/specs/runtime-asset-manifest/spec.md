## ADDED Requirements

### Requirement: Reproducible embedded-object manifest

The wang-aot build script SHALL generate checkout-relative Rust source with a deterministic object order, preferring canonical Windows runtime names over auxiliary prefix matches. It MUST NOT silently discard directory read errors other than a missing directory.

#### Scenario: Equivalent checkouts

- **WHEN** the same object names exist under distinct checkout paths or are enumerated in different orders
- **THEN** the generated manifest is identical and includes the original filenames as escaped Rust literals

#### Scenario: Ambiguous prefix

- **WHEN** the canonical Windows runtime name and another object with the same selector prefix both exist
- **THEN** the canonical object precedes the other match

#### Scenario: Invalid directory

- **WHEN** the assets entry is a file, not a directory
- **THEN** manifest discovery reports an error instead of producing a partial result

### Requirement: Windows runtime preparation notice

An x64 MSVC Windows target missing a standard runtime object SHALL receive a Cargo warning identifying the missing object and the local rebuild command. The notice MUST NOT invoke an external compiler or force a VM fallback.

#### Scenario: Partial or missing asset set

- **WHEN** only the tracked freestanding object or no runtime objects exist
- **THEN** the script still emits a manifest and names the missing companions

#### Scenario: Full asset set

- **WHEN** all four standard runtime objects are present
- **THEN** the incomplete-set warning is absent
