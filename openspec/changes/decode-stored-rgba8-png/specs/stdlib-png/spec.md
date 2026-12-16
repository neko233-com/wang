## ADDED Requirements

### Requirement: PNG-Bounded stored RGBA8 decoder

The Wang decoder MUST check input and output byte limits and accept only non-interlaced RGBA8 with IHDR, consecutive IDAT chunks and IEND. It MUST verify chunk CRC32, zlib header, stored block lengths and Adler32, reconstruct filters 0–4, and return tightly packed channels including RGB under zero alpha. Unsupported modes and malformed streams MUST return no partial image.

#### Scenario: Chunk boundaries do not alter pixels

- **GIVEN** a valid fixture splitting zlib fields and scanlines across IDAT and stored-block boundaries
- **WHEN** the bounded Wang decoder reads it
- **THEN** exact RGBA bytes are returned, including transparent colors, without altering the input

#### Scenario: Decoder does not claim broader PNG support

- **GIVEN** Huffman DEFLATE, dictionary use, arbitrary PNG chunk types or an out-of-budget window
- **WHEN** the Wang decoder is called
- **THEN** it refuses with no decoded bytes; the existing Wang encoder and restricted inspector remain unchanged
