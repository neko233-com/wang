## ADDED Requirements

### Requirement: One-shot JSON analysis reports checked cold initializer runtime failures

When checked cold initialization fails at runtime, one-shot JSON analysis SHALL emit one complete `wang-analysis/1` error document and return a nonzero command exit status. It SHALL preserve normally captured program stdout and completed samples, include the existing rendered diagnostic, and SHALL NOT start main. A compile or preflight refusal remains outside this runtime report.

#### Scenario: Checked initializer emits output and fails

- **WHEN** one-shot JSON analysis evaluates a checked initializer that outputs text before a runtime failure
- **THEN** the output SHALL appear as an encoded stdout field, the terminal stack SHALL be empty, and the main entry SHALL remain unexecuted
