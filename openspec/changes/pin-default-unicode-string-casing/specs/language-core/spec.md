## ADDED Requirements

### Requirement: Pinned default Unicode string casing

String ToUpper and ToLower MUST implement Unicode 17.0 default full casing in both VM and native outputs. Casing MUST preserve unchanged scalars and support multiscalar mappings and default final sigma context. Locale-specific rules, normalization and case folding are not part of these methods.

#### Scenario: Expanding scalar mappings are preserved
- **WHEN** uppercase or lowercase has a default mapping to multiple Unicode scalars
- **THEN** both execution paths emit all mapped scalars in order, independent of operating system locale.

#### Scenario: Sigma uses the surrounding cased context
- **WHEN** capital sigma is preceded by cased text and not followed by cased text after ignoring Case_Ignorable scalars
- **THEN** its lowercase is final sigma; otherwise it is the normal lowercase sigma.

#### Scenario: No casing means no native table
- **WHEN** no retained native function uses string casing
- **THEN** the compiler MUST NOT emit the casing data table into the native image.
