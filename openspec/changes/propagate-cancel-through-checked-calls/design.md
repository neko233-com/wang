## Design

Check the current task after the checked Wang call, using the existing generated scope cleanup. The checked fallible closure excludes owned helper results and partially evaluated ownership operands without a drop path. A staged take class transfer carries a shallow class slot; aborting before the call does not transfer it or require a new heap-free operation. A live task still observes false when a helper joins a cancelled target.

This bounded change does not generalize cancellation propagation across arbitrary unchecked call graphs or FFI callbacks.
