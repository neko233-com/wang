## Why

Even identity-like marked free functions currently cannot share a reusable
checked scalar helper. The normal checker rejects return leaf(x), and the
one-shot instance walker cannot visit callees requested by concrete clones.

## Change

Permit one marked direct same-module forwarding return per marked free
template and verify the entire qualified chain. Use the existing concrete
instance table, compiler and runtimes. No new surface syntax or erased
fallback is introduced. Methods retain their previous body restrictions.
