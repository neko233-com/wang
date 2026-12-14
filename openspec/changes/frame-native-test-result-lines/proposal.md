## Why

A passing native test ending in `Io.Print("step one")` currently exits zero in its generated image but fails the CLI's strict count. The terminal status is appended to user output instead of starting its own line.

## What Changes

Frame status rows in both native test wrappers. Keep the CLI's whole-line validation, case order, counts and exit handling. Remove only the test delimiter at display time; preserve the user's blank lines and support prior standalone status rows.

## Capabilities

### Modified Capabilities
- `testing-runner`: keep native per-case status observable after partial output.

## Impact

Test-only native output and CLI presentation. No regular output changes, function ABI changes, new dependencies or VM fallback. Consumers reading test executables directly should read the separate status lines and account for the private framing bytes.
