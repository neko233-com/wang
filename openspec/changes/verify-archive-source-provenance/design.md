## Design

Reuse one strict source snapshot for stable symbols, archive claims and verifier expectations. Opt-in packing chooses canonical module transport names and sorted source and link records. The normal archive header shape is reused via an additive envelope, so ordinary runtime decode remains separate from verification.

The verifier reads bounded archive data, rejects absent claims and duplicate rows, and compares actual archive sources and execution inputs with independently recomputed local input. It never invokes archive source lowering, a VM or lifecycle hooks. A source hash or asserted lock in the archive alone conveys no trust. Different source pins and exact source bytes are validated separately.

Limit V1 to server/default-profile archives, explicit local package namespace, actual locked Git source and trusted embedded libraries. Changing dependency transport paths is not a hot state migration guarantee. No signing keys or remote authority.
