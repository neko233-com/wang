## ADDED Requirements

### Requirement: Checked VM hot initializer console output is published only after commit

A preserving VM load SHALL stage `Io.Print`, `Io.Println`, and `Io.Eprintln` in order across both sinks without calling the host. Staging SHALL admit at most 1,024 writes and 1 MiB of UTF-8, counting empty writes and added newlines. Commit SHALL publish each staged write once in order after retiring replaced VM project and globals, without revoking independent in-flight ownership. Cold and ordinary calls SHALL retain immediate console behavior.

#### Scenario: Rejected candidate writes to both outputs

- **WHEN** a provisional initializer prints to both sinks and a later initializer fails
- **THEN** the old project and hot state SHALL remain serving without the candidate's output or a successful reload count increment

#### Scenario: Successful candidate prints across both sinks

- **WHEN** a preserving replacement commits after interleaving buffered stdout and stderr writes
- **THEN** the host SHALL see each original write once, to the original sink and in evaluation order, after the VM has released its inactive old-generation ownership

#### Scenario: Candidate exceeds a staging bound

- **WHEN** a provisional initializer attempts a write beyond either queue bound
- **THEN** the VM SHALL reject the candidate with `E_HOT_RELOAD_OUTPUT_LIMIT` and SHALL NOT publish any candidate output

#### Scenario: Exact staging bounds and byte accounting

- **WHEN** a provisional initializer reaches 1,024 calls or 1 MiB of UTF-8 text without exceeding either limit
- **THEN** it SHALL still be eligible to commit; an empty write SHALL count as a call and the added newline of a line write SHALL count toward the byte limit

#### Scenario: Ordinary output and independent owners

- **WHEN** a cold initializer or an ordinary call writes to the console, or a preserving replacement commits while another owner retains the old generation
- **THEN** the cold or ordinary write SHALL reach its host sink immediately, and the preserving commit SHALL NOT revoke the independently retained generation

### Requirement: Checked VM hot initializer cannot consume console input

The VM SHALL reject checked `Io.ReadLine` reached during provisional hot initialization without calling the host reader. Cold or committed execution SHALL retain ordinary input behavior.

#### Scenario: Provisional input is not consumed

- **WHEN** a hot candidate attempts to read a waiting console input line
- **THEN** it SHALL fail with `E_HOT_RELOAD_UNCOMMITTED_IO`, and the still-installed old program SHALL be able to read the same input afterward
