## Decision

The host passes its constant version and three scalar byte sizes, not a pointer to another versioned struct and not a value echoed from the DLL. The implementation compares all four inputs against its own v1 constant and repr(C) types before configuration access. Mismatch is status 10; with a matching layout a null config or output is status 1. Only the success path publishes an engine. Cleanup uses the original shutdown export.

These checks detect disagreement, not equal-size field permutations or invalid pointers. The host supplies valid, naturally laid-out, disjoint storage and serializes access. A DLL without the export is a deployment error for this consumer; no retry via the old entry.

## Evidence boundary

MSVC x64 C static assertions and a Rust test separately pin the public layouts, including WangError. The external host uses the DLL import library and an adjacent matching DLL. Its refusal checks use complete, valid allocations throughout, changing only declared scalar version/size values. The source guard proves ordering; an untouched output and no callbacks are not allocation counters.

A getter carrying only a container kind is not a transferable reference. Explicit retained children have independent release obligations. Neither opaque tokens nor transient text views are portable record data. WNGR1 bytes belong to the caller and do not grant access to an engine.

Previous evidence covers a real C# caller against a separate incompatible stub, C WNGR1 adjacent migration, and an in-process nested-handle test. None substitutes for checking this export on this DLL.
