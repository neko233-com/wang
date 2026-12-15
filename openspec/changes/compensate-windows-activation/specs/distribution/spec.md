## ADDED Requirements

### Requirement: Compensating Windows version activation

The PowerShell installer MUST preserve the prior known activation state on a recoverable failure during a version switch.

#### Scenario: Stage and activate a known local version

- **WHEN** explicit local selection, cached release activation or a successfully staged new extraction requests a version switch
- **THEN** the installer serializes cooperating activation calls, validates the direct installed target and any existing junction, and stages a replacement before moving the old known junction to a private sibling
- **AND** the selected link and any required persisted user PATH update are verified before the switch is reported successful
- **AND** activation does not follow or remove an unknown current entry or overwrite a concurrently observed unrelated PATH value

#### Scenario: Compensate a recoverable error

- **WHEN** moving the replacement junction or committing the user PATH update fails
- **THEN** the installer attempts to restore its previous verified junction and previous raw user PATH value and type, including absence
- **AND** it reports the primary failure, reports any incomplete compensation, and preserves an unrecoverable old-link backup rather than removing it
- **AND** it does not delete either installed version directory to restore selection

This is compensation for synchronous recoverable failures among cooperating calls, not atomic visibility for observers, power-loss or crash recovery, or an OS-wide transaction. Shell notification is independent of the committed activation.
