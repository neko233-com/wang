# Publish a new native generation directory

On Windows x64 MSVC, use a plain local package and the default server self-linker:

```powershell
wang build-bin . --publish-new --no-plugins -o release-v1
# Review the new directory. On a subsequent build use a different leaf.
wang build-bin . --publish-new --no-plugins -o release-v2
```

The output is a new single directory name under that explicit package, not an absolute target, existing directory, or nested path. The opt-in uses the local package fence, refuses lifecycle hooks and foreign roots, and never uses a package fetch or a native object cache. It builds into a verified private sibling and commits exactly the native PE, the COFF object, and `wang.pack.json` in one same-volume directory rename. The rename cannot replace an existing destination. Prior generations are not opened for writing; there is no activation step. The ordinary build and incremental/session behavior are unchanged.

For a reported failure, use the typed error to distinguish an occupied name from a failed preparation or directory commit. The tool only attempts to remove expected files in its original identified stage, and reports leftovers rather than recursing into an unexpected directory. Use a caller-owned local tree; concurrent external changes to the tree, process termination, filesystem failure/recovery, activation, and cross-volume upgrades are outside this protocol. This is publication of a complete new directory, not an atomic replacement of a live release or a claim of disk crash durability.
