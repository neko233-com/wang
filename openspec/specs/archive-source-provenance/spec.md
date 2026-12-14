# 归档来源核验

## Purpose

Match opt-in Wang archives against caller-authorized local checked source and locked Git objects, without inferring authenticity from the archive.

## Requirements

### Requirement: AP1-untrusted-source-claims — Opt-in archive source claims

A provenance archive writer MUST derive claims from checked local source, stable package namespaces and actual unique locked Git objects. It MUST describe exact bundled source bytes and the canonical owning module without storing authoritative symbol IDs. Standard-library bytes MUST be identified separately.

#### Scenario: Same sources and pins at different checkout paths
- **WHEN** a caller packs identical checked source and pin identities from different local paths
- **THEN** the archive claims and bytes MUST agree, while the normal runtime loader can still decode the package without treating those claims as authority

### Requirement: AP2-authorized-local-verification — Match all executable archive input

A stable-symbol query on an archive MUST require explicit local source authority and an independently rechecked lock. It MUST compare exact source bytes, entry, canonical package links, capabilities, policy, target, ABI and source claims. Only the checked local view can issue stable IDs.

#### Scenario: Reference locks do not match the archive
- **WHEN** an archive includes claims but fails to match the caller's source or actual installed pin, even if the file content would otherwise appear identical
- **THEN** verification MUST reject without emitting symbol IDs or repairing the cache

#### Scenario: Identical stable IDs across distinct archives
- **WHEN** independent archives are built from matching local references before and after permitted declaration renames or import reordering
- **THEN** verification MUST keep the opted-in identities stable while reporting each archive's own file hash

### Requirement: AP3-read-only-fail-closed — No execution, no automatic trust

The verifier MUST treat archives as bounded data, reject absent or malformed provenance, unsupported versions and duplicate files, source claims or links. Writer and verifier MUST NOT run Wang code or lifecycle hooks or mutate Git state. Existing archive execution and old pack behavior MUST remain unchanged.

#### Scenario: An attacker edits claims or graph metadata
- **WHEN** a source, receipt, capability or link is changed, even with a recomputed digest, or an input contains duplicate links or files
- **THEN** the stable query MUST refuse it without executing any archived source

#### Scenario: A legacy or independently unverifiable archive
- **WHEN** an archive has no claims or the caller supplies no authorized source
- **THEN** the stable query MUST refuse provenance rather than inferring it from display labels or stored paths
