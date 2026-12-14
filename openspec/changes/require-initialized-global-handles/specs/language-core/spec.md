## ADDED Requirements

### Requirement: Explicit initialization of non-defaultable global handles
A typed global of memview, Channel, Task, Cancellation, Rc, Arc, Weak, Arena or ArenaRef without an initializer MUST report E_GLOBAL_INIT_REQUIRED at its declaration during ordinary checking. Existing scalar and collection defaults are unchanged; explicit initializers follow the normal type rules.

#### Scenario: A typed global view cannot start as void
- **WHEN** `var window: memview;` is declared
- **THEN** normal checking rejects the declaration before any runtime read.

#### Scenario: Explicit views and existing defaults
- **WHEN** a memview global is explicitly initialized from an earlier bytes global and scalar/list globals omit valid defaults
- **THEN** the view is readable and scalar/list defaults remain observable on the VM and native supported paths.
