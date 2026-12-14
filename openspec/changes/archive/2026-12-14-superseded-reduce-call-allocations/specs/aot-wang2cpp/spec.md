## ADDED Requirements
### Requirement: Transient call argument storage
For synchronous calls with fixed arity, wang2cpp SHALL avoid an owning heap vector solely to pack arguments. The implementation MUST preserve order within a list, local rebinding, shared object identity, nested calls and retained values.
#### Scenario: Use after return
- **WHEN** one call passes another call's result into a container or callback
- **THEN** retained elements and returned objects remain valid after caller temporaries are destroyed
#### Scenario: Native game loop
- **WHEN** repeated numeric direct calls and list operations are generated
- **THEN** transient argument packing does not require constructing an owning vector on each call and game trace outputs are unchanged
