## Design

- Reuse source-file provenance, declaration identities, qualified visibility, argument coercion, result typing, and the resolved ordinary call. Gate before resolution for any payload-bearing signature, including return-only factories; reject a missing owner import by canonical identity, not syntax or case shape.
- VM executes that same ordered call against checked parameter/result types and rejects all named signatures at the generic/host invocation boundary before effects. C embedding returns its existing unsupported-value status without decoding a payload or filling the output. The only native representation remains the existing compilation-local word, independent of source-public visibility.
- No new transfer, box, reachability root, type/word on disk or wire metadata. No expansion of the existing annotation, task or external ABI policies.
