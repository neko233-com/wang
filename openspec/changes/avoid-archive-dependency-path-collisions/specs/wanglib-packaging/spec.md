## ADDED Requirements

### Requirement: Local archive paths take precedence over synthetic dependency roots

Ordinary archive encoding MUST keep project-relative module names and checked file order. It MUST assign each external package root, in first checked encounter order, the smallest unallocated nonnegative `deps/pkgN` folder not used by any checked local module. Matching MUST use the archive's case-sensitive slash-normalized keys with leading `./` removed. Each package MUST keep its relative file layout and checked package links MUST refer to the corresponding emitted names.

#### Scenario: A dependency is visited before its conflicting local file

- **WHEN** a checked program imports a sibling path package with entry `main.wang` and a project file `deps/pkg0/main.wang`, in either order
- **THEN** the local path remains unchanged, the dependency and its relative imports use `deps/pkg1/`, and the cold archive resolves both modules without loose sources.

#### Scenario: More than one occupied folder and dependency

- **WHEN** local modules use `deps/pkg0/` and `deps/pkg2/` and two external roots are encountered
- **THEN** they receive `deps/pkg1/` and `deps/pkg3/`, respectively, with stable names and checked links on repeat encoding.

#### Scenario: Similar names do not reserve a numbered slot

- **WHEN** only `deps/pkg00/` and `deps/Pkg0/` are used locally
- **THEN** the first external package still receives `deps/pkg0/`.

#### Scenario: Duplicate files in an input archive

- **WHEN** a supplied archive contains two modules whose names normalize to the same key
- **THEN** the reader still rejects it with `E_ARCHIVE_DUPLICATE`.
