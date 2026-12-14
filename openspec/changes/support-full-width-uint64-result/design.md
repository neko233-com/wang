## Context

`Option<uint64>` introduced an independent tag without creating a public ABI. VM InlineSumValue already stores both layout and split tag; its ordinary constructor, match and Result propagation can already transfer full payload bits if the supported Result domain is checked centrally.

## Decisions

- Admit only `Result<uint64, int32>` beyond the packed domain. Existing contextual construction rules and all escape checks apply unchanged.
- Share one native checked inline-sum encode, variant test and typed decode for packed and split carriers. Win64 private I32X4 lanes are low bits, high bits, tag and zero. Split Ok has tag 0 and all uint64 bits, split Err has tag 1 and the zero-extended raw int32 low lane. Typed Err decoding sign-extends from 32 bits.
- Preserve the one checked propagation plan: evaluate the input once, branch on its carrier, recover the selected typed payload and encode with the output carrier. Both return edges retain the normal cleanup. No arbitrary expression-level propagation.
- This is not a C/host ABI, hot storage, type-erased or container layout. No new heap allocation or public language vector is involved.
