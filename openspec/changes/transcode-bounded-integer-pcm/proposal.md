## Why

The existing Wang PCM16 WAVE tools cannot consume common integer PCM input at other bit depths without an external conversion tool.

## What Changes

Add an in-Wang conversion to canonical mono/stereo PCM16 WAVE from a bounded classic integer PCM RIFF/WAVE window. Preserve rate, channel order and ordinary PCM16 APIs. Do not resample, remix, preserve metadata, or accept floating-point or extensible WAVE.
