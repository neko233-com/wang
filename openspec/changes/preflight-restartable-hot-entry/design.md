## Context

A valid checked project does not imply an application entry. The pending slot is consumed only at a restartable root statement. Once a replacement is installed, entry lookup on restart is too late to undo its effects.

## Decisions

Use one read-only entry resolver for VM execution and pending publication. Reject missing entries and parameter shapes other than zero or a single string array, following the existing script rule. Resolve before loading, without reading host arguments until the entry executes. Keep the explicit load and named-function APIs independent of this resolver. Route failure through the existing rejection path, not the restart sentinel.

## Boundaries

Ordinary execution failures after a valid entry starts are not transaction failures. Project-lifetime checks use weak handles without separate workers or external owners; they do not measure heap usage, native unloading or the lifetime of outstanding external references. No other target is exercised.
