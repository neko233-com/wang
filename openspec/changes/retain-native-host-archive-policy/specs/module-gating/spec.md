## ADDED Requirements

### Requirement: Retain the native C host archive module ceiling

The public native C host MUST install the baked ABI2 module policy with its checked plugin program. For a watched replacement, the VM MUST reject widening before initialization, even if the additional permission is unused. A failed installation MUST preserve the live program, hot state and policy. Same or narrower policy may commit. This does not grant owned worker shutdown or DLL unload authority.

#### Scenario: Unused widening and an unrestricted replacement are refused

- **WHEN** the ordinary plugin watcher supplies a valid archive with an additional unused permission or no ceiling
- **THEN** the live VM reports `E_HOT_RELOAD_POLICY_WIDEN` and retains the incumbent program and scalars.

#### Scenario: A failed narrower candidate does not narrow the incumbent

- **WHEN** its initialization fails and later a valid candidate has the incumbent policy
- **THEN** the prior policy and state survive the failure and the later candidate can commit.
