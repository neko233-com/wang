## Decision

Probe for the actual directory entry, without following it out of the discovery loop. An absent entry is optional; any other inspection error is terminal. Once an entry is found, require a regular target, read and decode it using the existing manifest parser, and propagate all errors. Valid file symlinks retain their previous behavior. A dangling symlink is an existing entry and cannot cause upward fallback. Directory roots use the same probe without searching ancestors.

Source watch already refuses a build with a discovery error and retains known watch inputs. It keeps the old generation and effective policy without submitting any new candidate; on repair it observes changed content and applies the existing monotonic policy transaction. This does not add new watches or make discovery and filesystem replacement atomic.
