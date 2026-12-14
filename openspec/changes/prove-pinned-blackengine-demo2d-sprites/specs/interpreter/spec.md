## ADDED Requirements

### Requirement: R14-windows-consumer-sprite-batch — Real Demo2D sprite-batch acceptance

An opt-in Windows x64 consuming probe MUST stage the consumer's pinned Demo2D template, read real bounded sprite tuples over the existing Embed ABI, and draw them with the unmodified sprite shader and official atlas in a hidden hardware WGL process. It MUST NOT derive a claim from synthetic sprite tuples or edit the consumer checkout. The evidence does not require 2D D3D12, other templates, particle/duo APIs, visible presentation or throughput claims.

#### Scenario: Actual Demo2D input changes the sprite sequence and rendered pixels

- **WHEN** a hidden player built with the real template receives right, left and reset input through the stock keyboard mapping
- **THEN** the host verifies and copies each 8-value tuple, observes signed facing and fractional opacity, and reads back changed WGL pixels
- **AND** resetting restores the original batch and all initial BGRA bytes
