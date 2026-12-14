## Decisions

Do not register an erased method just to validate its annotation. When
registering a generic class template, pass its source field and method
annotations to the ordinary contract registry. For the recognized
implemented contracts, these positions report E_EFFECT_TARGET; named
unimplemented contracts retain E_EFFECT_UNSUPPORTED. Preserve source
module and annotation span. Unknown annotations do not become contracts.

Keep the existing typed transitive function proof for valid targets.
A completed seeded integer kernel can be deterministic even when its
caller is a cancellable task. External interruption can withhold a
result; that is not a different completed value. This change does not
alter evaluation, clocks, RNG, task policy or ABIs.
