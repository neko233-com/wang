## ADDED Requirements

### Requirement: Native plugin archive content observation

The native plugin watcher MUST use the exact archive bytes passed to its decoder for observation identity. It MUST keep the existing native-plugin admission checks and VM commit boundary. One-shot launch MUST NOT start an observer.

#### Scenario: Preserve live state across ordinary archive observations
- **WHEN** an embedded Win64 player observes a touched archive with identical bytes
- **THEN** it MUST NOT restart the running plugin
- **AND WHEN** a checked compatible replacement preserves length and modification time
- **THEN** it MUST install it at the VM boundary, preserving hot state, and still reject a later incompatible candidate without replacing the running plugin
