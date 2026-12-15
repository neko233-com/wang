## Why

Lexical receiver tracking covers an interface local chosen by statement branches. A value-producing Boolean match can select the same concrete classes but previously supplied no receiver proof. A called implementation can read a required global before it has a value.

## What Changes

- Reuse the checked exhaustive Boolean match and complete class literal proof to recognize exact implementation candidates for a lexical interface local.
- **BREAKING**: a cold initializer whose proven receiver can call an implementation that reads an unready global is rejected at the initiating call.
- Preserve subject, arm and dispatch execution, as well as prior handling of guarded, partial or indirect expressions. No VM, AOT, archive or ABI changes.

## Capabilities

### Modified Capabilities
- `language-core`: cold global reads via a receiver selected by a Boolean value match.
