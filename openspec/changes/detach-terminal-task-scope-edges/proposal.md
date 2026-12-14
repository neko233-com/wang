## Why

Completed scoped child Tasks still point to their parent after their outcome has been delivered and aggregated. Removing that obsolete edge is a prerequisite for later Task retention work, not reclamation of the existing permanent registries.

## What Changes

- Detach the completed child's parent notification link only on terminal publication, preserving already delivered outcomes and ancestor checks.
- Prove ordinary nested scope behavior, aliases, inherited cancellation and failure with the Windows VM and default PE, and measure live versus terminal links in the private same-object observer.
- No registry frees, Task admission/key change, invocation-block change, public API or memory/speed claim.

## Capabilities

### Modified Capabilities

- coroutines: terminal scope link retirement after existing structured outcome propagation.