## Decisions

Validate before source checking and before Git-VCS dependency resolution.
A missing lock is legal. A broken or unsupported existing lock is an error,
even when a caller explicitly asks to update package revisions. Source watch
keeps optional input paths separately from the count of existing files and
does not publish a candidate that failed lock validation.
