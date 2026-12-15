## ADDED Requirements

### Requirement: Bounded local workspace editor checks

`wang check PATH --all --json --session` MUST reuse the existing bounded check-session transport and check the current source of a fixed, explicitly selected local workspace. It MUST report one compact `wang-workspace-check/1` reply per valid check by ordinal relative member path. Failed current members MUST NOT return old success results. Standalone sessions and non-session invocations retain their existing behavior.

#### Scenario: Workspace member changes during a session

- **WHEN** two members share a package name and a later check changes one member's valid source into a normal type error
- **THEN** the reply keeps the two member identities distinct, reports the current failed member with a relative UTF-8 source span, and can reuse the unchanged member only after the usual source check validates its inputs
- **AND** restoring the source permits a later successful check without requiring a new session

#### Scenario: Workspace scope cannot be authorized

- **WHEN** the explicit root or member paths redirect outside the trusted scope, workspace discovery exceeds its limits, or the fixed member set changes
- **THEN** the editor session refuses rather than reading redirected inputs or rebinding a changed set
- **AND** it does not run applications, hooks, Git or codegen, and writes no lock, cache or output files

#### Scenario: An imported dependency is not an ordinary local workspace path

- **WHEN** checking encounters a Git dependency, a redirected source/config path, or a path dependency outside the selected workspace
- **THEN** admission fails before resolution or data reads outside the workspace; the failed member reports a current diagnostic without leaking raw workstation paths
