## Observed

On f93dbab the annotated vector integrator failed checking and building. The unannotated twin passed source VM and actual default Windows PE with exit code zero; the PE reported alloc_n=0 and a real class construction control reported alloc_n=2. VM live_slots=0 is only a live tracked-container sample. The VM still holds the inline vector in Rust and allocates its own argument/frame bookkeeping.

## Decision

Allow only the existing Float32x4 value shape in the NoAlloc type arm. Resolved value-only Simd operations already have a checked effect, and transitive helper checking already reaches the entire body. Do not allow byte load/store, aggregate construction, dynamic dispatch, or any other effect. Use the existing native process-wide Wang arena event counter, not timing or OS memory claims.
