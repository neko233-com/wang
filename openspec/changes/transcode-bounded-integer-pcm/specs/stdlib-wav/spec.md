## ADDED Requirements

### Requirement: WAVE convertible bounded integer PCM

The Wang converter MUST validate the complete RIFF window and input, frame, chunk and output budgets before allocating output. It MUST accept classic mono/stereo unsigned PCM8 and signed little-endian PCM16, PCM24 and PCM32; preserve rate and channel order; and emit canonical PCM16 without partial output on failure. Existing PCM16-only APIs MUST remain unchanged.

#### Scenario: Integer conversion has deterministic rounding

- **GIVEN** legal PCM8, PCM24 or PCM32 frames with extrema, half-way and nearby sample values
- **WHEN** the checked converter produces PCM16
- **THEN** PCM8 is centered and shifted by eight bits; PCM24/32 are rounded nearest with ties away from zero and saturated to the signed PCM16 range

#### Scenario: Parsing rejects before publishing any output

- **GIVEN** unsupported float or extensible input, malformed padding or chunk extent, a partial frame, an unrepresentable output byte rate, or an exceeded budget
- **WHEN** conversion is requested
- **THEN** it returns a diagnostic status with no output bytes; no resampling, remixing or metadata preservation is implied
