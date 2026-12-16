## Why

A checked local Boolean match with a guard can select a nominal implementation of an interface method. Omitting the method dependency loses a reachable cold initialization read.

## What Changes

- Track exact implementation classes through bounded literal and wildcard Boolean match arms with guards.
- Keep normal expression scanning and interface dispatch in both backends unchanged.

## Impact

- Affected specs: language-core.
- Affected code: cold initialization local receiver analysis only.
