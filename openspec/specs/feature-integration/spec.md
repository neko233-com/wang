# Feature integration

## Purpose

Coordinate reviewed Wang work on main with exact, local-first Windows and Linux evidence. Hosting and release operations remain separate.

## Requirements

### Requirement: Feature PR integration

The Wang integration helper MUST use main as the sole base for explicitly selected same-repository `feat/*` branches. Each head MUST be pinned to a local commit, match the published head and contain the current main commit. The helper MUST NOT push, start or poll hosted CI, submit a merge, modify protections, or publish a release. Opening a PR is not merge authorization.

#### Scenario: Independent lanes
- **WHEN** local and published heads match the selected lanes and include current main
- **THEN** create or reuse the current account's non-draft PRs to main, report their URLs, source and base SHAs, and stop.

#### Scenario: Stable locally verified candidate
- **WHEN** a maintainer explicitly reviews the exact candidate and the required local Windows stable gate passed for that SHA during the Windows-first phase
- **THEN** the maintainer may separately submit a normal main fast-forward or use a reviewed PR according to the existing protection. Additional platforms are validated as needed; routine pushes and PRs do not require hosted CI.

#### Scenario: Concurrent update or missing evidence
- **WHEN** either SHA changes, local evidence is absent or failed, or an applicable review or protection prevents the merge
- **THEN** stop promotion, preserve all source and base work, and revalidate after the blocker is addressed. Never use a skipped check as evidence.
