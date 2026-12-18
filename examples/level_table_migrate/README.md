# Level table migration

This independent Wang package migrates a small level's authored tile records, applies a material edit by stable tile ID, and produces the canonical V2 asset bytes. It is a local example format, not Wang's archive or host record formats. The checked-in V1 and expected V2 fixtures are ordinary independently calculated bytes. The default entry does not open files: a caller can choose how to persist the returned buffer.

`wang run examples/level_table_migrate`

The first line of output is `tiles 3; material 12=3`; the second is the complete 56-byte V2 asset as lowercase hex. Both a row budget and a byte budget can refuse a valid asset with no partial output payload; the fixture retries the same source without changing it.

## Publish to disk on Windows

Use the **inner** 44 bytes from the default example, not its enclosing pack. Exact hex for the input and expected output, respectively:

```text
4c564c54010000000300000018000000070000000c0000001e000000090000000b0000000500000070638511
4c564c54020000000300000024000000070000000c0000001e000000090000000b00000005000000000000000300000000000000c2549251
```

From a private working directory, seed the known V1 bytes as `source.lvl` and the existing asset as `current.lvl`. Invoke the separate explicit entry: `wang run path/to/examples/level_table_migrate/src/Publish.wang`. It acquires a reservation on the companion `current.lock`, reads at most the 44-byte source budget plus one EOF probe, uses the same checked codec, and publishes with one atomic binary replacement. It does not change `source.lvl`; it closes but keeps the companion. Cooperative writers use the same companion.

`-- --probe-budget` applies a 43-byte ingress limit and expects `LimitExceeded` for this valid V1 source, before decode or publication. It never truncates an existing asset on that refusal. This demonstration does not make a changing source file into a read snapshot, handle power-loss recovery, or roll back a replacement that has already committed.

## On-wire format

| Offset | Shape |
|---|---|
| 0 | Four ASCII bytes `LVLT` |
| 4 | Little-endian unsigned 32-bit version: 1 or 2 |
| 8 | Little-endian unsigned 32-bit row count |
| 12 | Little-endian unsigned 32-bit payload length |
| 16 | Little-endian signed 32-bit columns, no gaps: stable tile IDs, movement costs, and (V2 only) materials |
| After payload | Little-endian CRC32C, covering the complete header and payload, with no trailing bytes |

IDs are positive, unique, and ordered; costs are 1–10,000 and materials are 0–255. The current V2 payload adds material 0 to each V1 row. The decode window, version, full lengths, budget, checksum and all values are checked before allocating the detached table payload. The encoder uses a fresh destination and an existing checked four-byte write window for the magic before sharing its buffer with other calls. Returned output does not borrow the source or table.

CRC32C detects accidental damage; it is not authentication. This is not an on-disk transaction or a general save/migration framework. The codec itself has no file, clock, network, host ABI or engine dependency.
