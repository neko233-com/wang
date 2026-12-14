# Feature integration

## Purpose
This workflow is paused during the local foundation rebuild (see local-development). After explicit resumption, coordinate parallel, small Wang feature PRs against main while keeping review, language and platform gates mandatory.

## Requirements

### Requirement: Feature PR integration
The Wang integration helper MUST use main as the sole base for explicitly selected same-repository `feat/*` branches. Each head MUST be pinned to a local commit, match the remote head and contain the current main commit. Opening a PR is not merge authorization. The helper MUST NOT push, overwrite a branch, change repository settings, bypass protections, publish a release, or treat a skipped check as a pass.

#### Scenario: Independent lanes
- **WHEN** local and published heads match the selected lanes and include current main
- **THEN** create or reuse the current account's non-draft PRs to main, record their URLs and SHAs, and stop before merging by default

#### Scenario: Explicit reviewed head
- **WHEN** exactly one selected SHA has an explicit local review and zero-error language gate confirmation, no outstanding reviews or conflicts, and CI succeeded
- **THEN** recheck the pinned main and head commits, submit a head-pinned merge and report the actual merge commit

#### Scenario: Missing or unsuccessful checks
- **WHEN** any check fails, is cancelled, skipped or incomplete, or the actual pull-request CI lacks successful Check jobs for windows-latest, ubuntu-latest or macos-latest
- **THEN** do not merge; pending checks may be polled within a bounded waiting interval, never interpreted as success

#### Scenario: Concurrent update or blocked review
- **WHEN** the source or base SHA changes, the PR is a draft, a review is requested, changes are requested or the merge state is unresolved
- **THEN** do not submit the merge; leave the branch and PR intact for follow-up
