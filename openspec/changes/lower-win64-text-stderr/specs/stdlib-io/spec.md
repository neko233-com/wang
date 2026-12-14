## ADDED Requirements

### Requirement: Checked string lines on Windows x64 standard error

On Windows x64 MSVC, a reachable checked `Io.Eprintln(string)` MUST evaluate its argument once and, on a healthy redirected standard error handle, write exactly the string's UTF-8 bytes and one LF. It MUST NOT write the line to standard output, mark a test failure, add diagnostic decoration or stop the program. This is a synchronous non-retaining use. No ordering between the two streams is guaranteed.

#### Scenario: Text bytes remain separate from normal results

- **WHEN** a program emits an empty line, text with a NUL and supplementary scalar, and text already ending in LF, interleaved with normal output
- **THEN** standard error contains the complete bytes with an extra LF per call, including the empty line, and the original standard output is unchanged
- **AND** a side effect in an argument occurs once and its borrowed text can still be used afterwards

#### Scenario: Admission stays narrow

- **WHEN** a checked non-string argument reaches this native entry or its Io module is pruned
- **THEN** native compilation rejects it rather than reinterpreting the value or falling back to the VM
- **AND** a product with no reachable use does not import the private stderr helper from its generated code object

#### Scenario: A synchronous write makes limited progress

- **WHEN** a payload write reports only some of the bytes requested
- **THEN** the next write starts at the first unsent byte; failure, zero progress or an invalid count stops the call without retries or a fabricated success line
