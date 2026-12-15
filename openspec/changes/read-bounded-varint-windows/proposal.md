## Why

A reusable packet may contain subsequent fields or records after the bytes made available to a parser. The existing varint readers stop at physical capacity, so a caller needs a copied buffer to enforce a narrower readable range. The framing decoder already tracks how many prefix bytes it received.

## What changes

Add signed and unsigned window readers over the same Wang varint algorithm, use the known prefix length in framing, and demonstrate parsing only a live record in the existing padded-buffer documentation example. Keep the legacy functions and received frame ownership unchanged.
