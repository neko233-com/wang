## ADDED Requirements

### Requirement: Windows x64 self-linked player bootstrap

A Windows x64 self-linked player with an explicit plugin MUST check the packaged host ABI before invoking it with the UTF-8 archive path. It MUST use only the embedded host, or a sibling host when no trailer exists. It MUST fail without running the native entry if the requested host or archive cannot load. A player with plugins disabled or no requested plugin MUST use its native entry.

#### Scenario: Explicit embedded plugin loads and replaces in the same process
- **WHEN** a self-linked executable is launched with a supported `.wanglib` and a matching packaged host, then the archive is replaced while watching
- **THEN** it runs the replacement in the existing process; the native entry is not executed.

#### Scenario: Wrong host or archive target is rejected
- **WHEN** the embedded host lacks the expected ABI, the sibling host is missing, or the archive target is not supported
- **THEN** startup exits nonzero with a diagnostic and does not run the native entry.

#### Scenario: Default native and disabled plugin behavior
- **WHEN** no plugin is requested or the executable was built with `--no-plugins`
- **THEN** the native entry runs without loading the host.
