## Format and bounds

The decoder follows [RFC 1950](https://datatracker.ietf.org/doc/html/rfc1950) and [RFC 1951](https://datatracker.ietf.org/doc/html/rfc1951). It decodes canonical tables with fixed-size alphabets and checks the declared window against backwards distance, including overlapping copies.

`max_work` meters bit reads, table construction, stored transfers, writes, capacity allocation/copies, checksum and final materialization. It is an algorithmic work budget, not a wall-clock deadline or a claim that live memory equals output length. Growth temporarily holds old and new buffers, each no larger than the output limit.

The output is owned and returned only after exact stream exhaustion and checksum verification. Nonsemantic padding bits in the final consumed byte are ignored. The strict profile admits an empty distance tree only as a single zero length, and rejects code 284 with its out-of-range extra bits.
