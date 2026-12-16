## ADDED Requirements

### Requirement: Offline bounded PCM16 rate reduction

Wang MUST offer integer box-filter reduction for checked mono/stereo PCM16 WAVE, including equal-rate identity samples. It MUST reject upsampling and apply input-byte, chunk, input-frame, output-frame and output-byte limits before exposing output. Channels retain their order and use nearest rounding with ties away from zero. Failure MUST return no output bytes.

#### Scenario: A partial last interval preserves the source tail

- **GIVEN** input whose duration is not an exact number of target intervals
- **WHEN** rate reduction completes
- **THEN** the output uses the ceiling frame count and averages the last interval over real samples only, without appending zeros

#### Scenario: Stereo and malformed input are independently bounded

- **GIVEN** stereo samples at signed endpoints, or a malformed/truncated RIFF or exceeded bound
- **WHEN** the offline converter runs
- **THEN** valid channels average independently without overflow, and invalid inputs leave no output
