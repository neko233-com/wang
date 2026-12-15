## ADDED Requirements

### Requirement: Fallible retained snapshot reads

A preserving VM load MUST refuse an unavailable mutable-state snapshot read with `E_HOT_SCHEMA_INCOMPATIBLE` and its state path during preparation. Failure MUST NOT publish the candidate or count as a reload.

#### Scenario: Snapshot of retained storage
- **WHEN** an exclusive borrow prevents reading a retained ordinary class, bytes, JSON, array, list, set, queue or map needed by migration
- **THEN** the first such conflict in migration order rejects before candidate initialization, retaining the installed program and values
- **AND** the host may release the borrow and offer the candidate again

#### Scenario: A diagnostic needs the name of an unavailable object
- **WHEN** a mismatched or erased slot needs a diagnostic and its ordinary class name cannot be read
- **THEN** the VM uses a non-borrowing class label without losing the original refusal or state path

#### Scenario: Compatible storage has shared readers
- **WHEN** a host holds only shared reads of otherwise compatible snapshot storage
- **THEN** preserving migration may commit, old readers observe old contents and retained matching aliases share the new copy
