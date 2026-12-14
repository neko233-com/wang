## Decisions

Only marked two-type free functions obtain named slot metadata. After
ordinary signature collection, bind each bare T/U source name and bare
result by position. Require both slots to have an input and prove every
return matches the declared result slot before rechecking clones. Neither
TypeParam erasure nor contextual result expectation is an inference source.

Each argument fills its own scalar slot; repeating the same slot requires
the same exact type after usual literal settlement. An ordered concrete
tuple under the qualified template key generates one clone, fresh IDs,
and the existing VM/Cranelift direct-call convention. The 64-instance cap
is shared. Leave one-type keys and their forwarding graph unchanged.
Two-type methods, forwarding, constraints and non-scalar payloads fail
closed without introducing a new register or runtime ABI.
