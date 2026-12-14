## Decision

Sort and deduplicate the module allow and deny vectors in the loader's owned manifest copies before serialization, including all named profiles. Keep case, real set changes, selected profile identity, all other manifest fields, exact lock bytes and the ordered checked graph. Bump the private source key domain.

The actual Windows CLI proof uses a separate detached build with exactly one test-only change to its hard-coded DPAPI directory basename. It accesses neither the existing production namespace nor any alternate profile. The CLI, DPAPI protector, store and link implementation are unchanged.
