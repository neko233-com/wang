## ADDED Requirements

### Requirement: Win64 read-only process text is not a code-page projection

The standalone Windows product MUST decode process arguments and the displayed working directory using strict UTF-16 to UTF-8 conversion. Reads MUST NOT truncate valid text at a fixed byte offset, initialize or replace the sandbox root, change cwd, or grant a filesystem capability.

#### Scenario: Unicode, quotes and long arguments

- **WHEN** the product is launched with empty, quoted, space-containing, supplementary-plane, combining and long arguments
- **THEN** only the image name is omitted, each argument retains its exact Unicode scalar sequence, each bare call returns a fresh array and the equivalent Sys success envelope contains the ordered values

#### Scenario: Malformed process text

- **WHEN** the native argument reader receives unpaired UTF-16 surrogates
- **THEN** Sys.OsArgs returns an IoError with an empty path and null value, and the bare Os.Args reports a runtime error instead of publishing a replacement or prefix

#### Scenario: Cwd fits or changes size

- **WHEN** the initial wide directory size is sufficient or a complete retry succeeds
- **THEN** the native success envelope contains the complete directory in both path and value, and os.cwd reads the same string

#### Scenario: No usable cwd result

- **WHEN** the operating system returns no directory, the bounded retry cannot obtain a complete value, or the result is malformed
- **THEN** the native error envelope retains IoError, the message "cannot read current directory", an empty path and a null value
