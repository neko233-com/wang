## Why

The workspace resolver can discover both a package and its nested package. Re-running the same unrestricted recursive test walk for each member executes the child's files twice and can report an empty parent as covered under `--strict`.

## Change

Use the established workspace member roots to bound test discovery for each member, consistently for VM, native and group listing. Plain selection, package resolution, lifecycle and strict reporting remain as before.
