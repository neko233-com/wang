## Why
An otherwise valid formatter rewrite can silently move two spaces from before a CRLF to after it inside a multiline raw string nested in interpolation. Parsing the output again cannot detect the value change.

## What Changes
Use original literal token byte spans from the existing lexer when scanning braces and deciding whether a line boundary is protected. Do not independently toggle quote state. Preserve the CLI syntax gate, editor fallback on malformed literal ranges, and the existing surrounding indentation, blank-line and EOL policy.

## Impact
The shared Rust formatter, its golden and VM matrix, and tooling guidance. No lexer, parser, syntax, plugin protocol or external API changes.
