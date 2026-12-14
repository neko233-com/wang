## Why
The package's own cursor commands swallow subsequent labels in plain output, and hyperlink metadata is counted as visible text. A padding loop that re-measures the same malformed prefix may not make progress.

## What Changes
- Recognize the package's CSI controls and OSC 8 link wrappers while keeping unsupported or incomplete bytes literal.
- Measure in Unicode scalars. Determine padding once and check representable encoded size before constructing spaces.
- Verify nested style and link labels, cursor controls, truncated input, tables and the original CLI example. No raw escape probes on a terminal.

## Capabilities
### New Capabilities
None.

### Modified Capabilities
- `stdlib-cli`: visible text, literal recovery and padding bounds.

## Impact
Only cli.wang, its hand-written cli.test.wang, docs/cli.md, the stdlib-cli spec and this change. No signature, layout, runtime, permission, package or dependency changes. Plain previews no longer lose text or expose supported hyperlink metadata. Unknown sequences may now retain ESC bytes and must not be treated as sanitized output.
