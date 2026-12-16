## ADDED Requirements

### Requirement: Borrowed writes in checked nominal interface methods

Checked ownership analysis MUST visit the eligible source-owned implementations of a reachable resolved interface method using the interface's qualified identity and declared method. Existing write checks MUST apply to tracked read-only arguments there. Unrelated methods, including same-named methods belonging to other nominal interfaces, MUST NOT gain reachability from that call.

#### Scenario: Borrowed view write through an interface target
- **GIVEN** an app whose interface call can enter a source implementation with a tracked borrowed view argument
- **WHEN** the implementation writes through a nested subview
- **THEN** the ownership checker reports E_BORROW_WRITE at the written alias

#### Scenario: Independent storage and unrelated method identity are preserved
- **GIVEN** the selected supplier writes only to independently owned storage and another interface shares the short method name
- **WHEN** checked ownership walks the program from its entry
- **THEN** the independent write is allowed and the unrelated interface does not become reachable
