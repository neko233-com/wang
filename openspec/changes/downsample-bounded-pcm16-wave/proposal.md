## Why

Wang can inspect, extract or transcode PCM WAVE but cannot reduce sample rates for offline asset and voice fixtures without external DSP tooling.

## What Changes

Add `wav.downsample_pcm16` for offline, mono or stereo PCM16. A deterministic area/box filter integrates a rational source interval without floats. It is not an upsampler, a high-quality anti-alias filter, or a general audio mastering tool.
