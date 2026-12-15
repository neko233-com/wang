## ADDED Requirements

### Requirement: Immutable local query targets in global initialization

The checker MUST follow an invoked synchronous query callback through immutable local aliases of a resolved named function. An alias alone MUST NOT add a call.

#### Scenario: Reachable query reads an unready required global

- **WHEN** a global initializer reaches a sequence query with one or more proven local aliases of a named callback that can read a required global before its initialization completes
- **THEN** the checker reports E_GLOBAL_INIT_ORDER at the initiating call with notes for the actual reader and the required declaration

#### Scenario: Scope and reachability limit the invocation

- **WHEN** an alias is shadowed, its scope ends, or the query is skipped or uses a known empty immediate receiver
- **THEN** the checker does not attribute a call to the hidden, expired or uninvoked function
- **AND** a mutable or unknown binding cannot prove a target from its name or its earlier value
