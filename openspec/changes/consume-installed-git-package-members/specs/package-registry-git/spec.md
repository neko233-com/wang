## ADDED Requirements

### Requirement: Consume named Git package members from an installed checkout

For the explicitly opted-in installed graph, each declared Git package subdirectory MUST identify its own exact tracked manifest, entry and lock authority in the selected named checkout.
A resolved member SHALL not be interpreted as the repository root or as an arbitrary local path.
Ordinary source loads MUST establish the complete declared installed ownership before following imports.

#### Scenario: Import root and independently declared members

- **WHEN** a Wang application declares the existing root package and two member packages of one preinstalled named checkout
- **THEN** member source and declarations are read from their own package roots and locked Git blobs
- **AND** the exact named commit and selected member paths are retained in the application lock without switching the checkout

#### Scenario: Keep an unimported member's source under its declared owner

- **WHEN** a parent package's file import points inside a declared member that has not yet been imported by name
- **THEN** source checking and execution reject that file import, regardless of declaration or source import order

#### Scenario: Refuse an unsupported or inexact member

- **WHEN** a selected member is absent, redirected, escapes its package, names the wrong case or is not the bound Git source
- **THEN** resolution fails without advancing the checkout or replacing the application's previous lock
- **AND** an ordinary read does not acquire another source, reuse a repository root, or bypass the installed graph requirement

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** They SHALL NOT admit local path dependencies in this opt-in graph or fall back when the configured cache prefix is redirected.
