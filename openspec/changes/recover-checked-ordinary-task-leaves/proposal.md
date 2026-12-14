# Recover failures in bounded ordinary Task leaves

Use the existing checked failure cleanup for selected `Task.Launch` sites on
Windows x64 MSVC, preserving the unlinked lifetime of ordinary tasks. This first
slice has no worker arguments, dynamic target, calls to helpers, scheduler
primitives inside the worker, or generic recovery. It does not change the
ordinary error hook or reclaim task records or invocation storage.
