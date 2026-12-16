## ADDED Requirements

### Requirement: Checked VM hot initializer console output is published only after commit

A preserving VM load of an installed program SHALL stage `Io.Print`, `Io.Println`, and `Io.Eprintln` without invoking the host console, in one order across stdout and stderr. A staging buffer SHALL allow at most 1,024 writes and 1 MiB of UTF-8 text, including the added newlines; empty writes SHALL count toward the write limit. Successful commit SHALL publish the staged calls once in order after the VM retires its replaced project and globals. This requirement SHALL NOT revoke independent in-flight ownership. Cold and ordinary calls SHALL retain immediate console behavior.

#### Scenario: Rejected candidate writes to both outputs

- **WHEN** a provisional initializer prints to both sinks and a later initializer fails
- **THEN** the old project and hot state SHALL remain serving without the candidate's output or a successful reload count increment

#### Scenario: Successful candidate prints across both sinks

- **WHEN** a preserving replacement commits after interleaving buffered stdout and stderr writes
- **THEN** the host SHALL see each original write once, to the original sink and in evaluation order, after the VM has released its inactive old-generation ownership

#### Scenario: Candidate exceeds a staging bound

- **WHEN** a provisional initializer attempts a write beyond either queue bound
- **THEN** the VM SHALL reject the candidate with `E_HOT_RELOAD_OUTPUT_LIMIT` and SHALL NOT publish any candidate output

### Requirement: Checked VM hot initializer cannot consume console input

The VM SHALL reject checked `Io.ReadLine` reached during provisional hot initialization without calling the host reader. Cold or committed execution SHALL retain ordinary input behavior.

#### Scenario: Provisional input is not consumed

- **WHEN** a hot candidate attempts to read a waiting console input line
- **THEN** it SHALL fail with `E_HOT_RELOAD_UNCOMMITTED_IO`, and the still-installed old program SHALL be able to read the same input afterward
