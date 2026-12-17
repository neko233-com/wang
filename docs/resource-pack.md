# Explicit local resource packs (Windows x64 MSVC)

Resource packing is separate from building Wang code. Existing build commands
and code manifests do not change. The resource packer works only with explicit,
separate local source and store roots that the caller controls. The store must
already contain an ordinary writer.lock file and empty or previously used
shards/ and catalog/ directories. No current pointer, legacy fallback, search,
globbing, package hooks, downloads, or automatic publication is performed.

    wang resource-pack --source-root C:\Game\Inputs --store C:\Game\ResourceStore --plan assets.toml

The plan is a direct filename under the source root (up to 4 MiB of UTF-8 TOML).
Only explicit ASCII relative asset paths are accepted, using / between
components (up to 16 components and 240 bytes); dot segments, Windows devices, redirects
and duplicate/case-aliased or file/directory-colliding source keys are refused. Use exact canonical
spelling. The roots must be absolute, ordinary fixed-drive directories.

    version = 1
    namespace = "studio.game"
    [[groups]]
    id = "01010101010101010101010101010101"
    [[groups.assets]]
    id = "11111111111111111111111111111111"
    source = "maps/early.bin"
    len = "5"
    sha256 = "81db8ebbbbc69c6c6ad4a6aa92b76e0c08af547da236b9e2c9dbe1d8285a8130"

Supply plan fingerprints from your content pipeline. The example SHA-256 is
for five exact bytes, small, without a newline. IDs are fixed lowercase
16-byte hex, SHA-256 values are fixed lowercase 32-byte hex, and lengths are
canonical decimal u64 strings. Keep groups stable across edits, with strictly
increasing AssetIds across all groups. The current catalog root accepts at most
256 groups and 1024 assets per group; the plan byte limit may bind first.

Optionally add `--max-shard-bytes 67108864` to reject any declared group
whose complete shard exceeds 64 MiB. The budget is a positive canonical
decimal u64 byte count shared with your client verification policy. Each
group is checked individually (an aggregate may exceed the cap); a shard
exactly equal to the cap is accepted. An oversized group is named with its
actual byte count and limit before opening the store, verifying a prior
shard or opening any source asset. The packer never splits a group or
changes an ID automatically. If a single source asset is larger than the
limit, split it explicitly in the content pipeline or choose a higher budget.
Omit the option to retain the existing behavior and output format.

To reuse a previous snapshot, pass its exact independently retained
--prior-sha256 value from reuse_receipt_sha256. Without a pin, there is no
implicit prior snapshot. Reused assets do not reopen their original source
files, but their retained shard bytes are still read and hashed from the
private store; write amplification and read verification are different costs.
Metadata may change in an unchanged shard's catalog page when an earlier
asset changes size. Its digest-named payload does not change.

The JSON result reports distinct immutable keys, byte counts and logical
staging peak. It is an explicit handoff, not activation. Sealed unreachable
objects can remain on failed packaging. No guarantee against hostile changes
to the source/store directories, automatic cleanup, other platforms,
unlimited item cardinality or crash/power-loss durability is implied.

## Read one verified asset range (Windows x64 MSVC)

    wang resource-read --store C:\Game\ResourceStore --namespace studio.game --receipt-sha256 <V2-receipt-SHA-256> --asset <asset-ID> --offset 0 --length 5 --max-verify-bytes 1048576

The V2 receipt SHA-256 is an independent explicit pin, not a mutable
manifest path. Offsets, lengths and verification budgets are canonical
decimal u64 values. Successful stdout is exactly the verified raw range
(up to 1 MiB); verification errors produce no asset bytes. There is no
implicit current receipt, fallback, directory scan, writer lock, or store write.

The root and selected catalog page are checked against the pinned snapshot.
The read opens at most the selected shard and hashes its complete payload:
the explicit verification budget is checked before opening that shard.
An authenticated short read on a very large shard would need a separate
chunk index. This command does not imply sampled I/O performance, protection
against hostile directory mutation, or crash/power-loss guarantees.

## Reuse one verified shard across reads (Rust, Windows x64 MSVC)

The win64 local-store Rust API offers
`LocalResourceReader::begin_range_session(max_verify_bytes)` for game
code that reads several ranges from the same installed shard. The reader
must first admit an independently pinned V2 receipt. This is opt-in; the
one-shot Rust API and `wang resource-read` behave as before.

The session keeps exactly the last successfully selected payload handle
available for reuse. It checks directory custody and current exact on-disk
root and selected page against the admitted receipt on each valid request.
A nonempty miss verifies the full shard before returning a range. Reuse
checks and reads the same held read-only file without reopening or
rehashing it. The fixed budget is in whole-shard bytes, not range bytes.
Each successful result reports `VerifiedNow` with its actual hash bytes,
`ReusedHeld` with zero hash bytes, or `NoPayload` for a valid empty range.
A failed switch does not discard a different incumbent; an error on the
held payload or on the root/directory custody check clears its handle.

While held, ordinary Win64 opens for modification/deletion are denied.
Use `clear()` or drop the session before retiring that shard. This protects
the ordinary cooperating local file path, not a hostile local writer,
network files, other platforms, or power-loss recovery. A session caches
no payload bytes and does not authenticate just part of a previously
unverified shard.

## Compose multiple explicitly pinned packs (Rust)

A `ResourcePartitionIndex` sits above independent child packs rather than
raising their limits. Author stable ordered disjoint inclusive AssetId
intervals and unique partition IDs, with each row's exact child V2 receipt
and corresponding V1 root digest. The caller independently retains the top
index digest. Each interval reserves ownership even if its currently
authored assets occupy only part of it; gaps and missing children fail
without probing another row.

The codec admits up to 256 children (index metadata below 32 KiB), each with
its existing 256-group, 1024-assets-per-group and producer plan-size caps.
There is no flattened global offset or claim of real large-disk performance.
`PartitionedLocalResourceReader` (Windows x64 MSVC) accepts the top index
bytes directly, reads only the selected child and checks its root and
ordered asset bounds before using the existing verified range path. It
accepts no ambient pointer or store write. Its range API has no CLI,
automated rebalance or activation workflow is provided here.

## Update one selected resource partition (Rust, Windows x64 MSVC)

Call `prepare_local_resource_partition_update` with the already admitted
digest-pinned top index, one explicit stable partition ID, one bounded source
plan and a positive shard byte cap. The plan must be nonempty and all asset
IDs must stay within the selected reserved interval. The producer checks
these requirements and namespace before opening the destination or any
asset. It verifies only that child's prior pinned receipt/root, uses the
ordinary writer and retained shard verification, and reads back the
prepared child's new receipt/root before handing off the canonical new index.

The encoded index is returned in memory. Only that child's two digest pins
can change; other intervals, IDs and pins are copied without opening
siblings. Old referenced files are not replaced or deleted. This does not
prove whether unavailable siblings are installed. A failed update returns
no new top index but may leave newly sealed unreachable child files.
There is no active pointer, GC, first-enrollment API, rebalancing, CLI or
crash-atomic publication.

## Publish one pinned partition revision (Rust, Windows x64 MSVC)

After preparing a candidate, call `publish_local_resource_partition_revision`
with the separately retained digests of the installed parent and the exact
canonical candidate bytes, the namespace and one explicit partition ID.
Publication holds the pinned parent open under the local writer lease. The
candidate must have the same ordered rows, stable IDs and reserved intervals;
only the selected child's receipt and root digests may differ. The selected
prior and candidate pins are checked against their receipt/root metadata and
asset bounds. Sibling rows are unchanged and their files are not opened. No
shard payload is scanned by publication.

A successful call adds only `catalog/<candidate-sha256>.parts` by content
digest, reads it back, and returns its key and logical bytes newly added.
Reusing an exact existing candidate adds zero bytes. A conflicting file at
the candidate key is never replaced. The parent remains independently readable
by its own digest. This is not activation, a current-pointer update, rollback
or crash/power-loss recovery. A final readback failure can leave an unreachable
newly added candidate rather than removing it.

## Export a candidate from an existing V2 receipt (Windows x64 MSVC)

    wang resource-partition-candidate --store C:\Game\ResourceStore --namespace studio.game --parent-sha256 <parent-SHA256> --partition-id <partition-ID> --child-receipt-sha256 <receipt-SHA256>

The independently pinned parent `.parts` index and selected replacement V2
receipt must already be installed in the same store. The command verifies
only the selected prior and replacement receipt/root metadata and asset
bounds; the replacement root pin comes from the authenticated V2 receipt.
Only the selected row's two pins may change. This export never opens the
writer lock, scans siblings or reads payloads, and never publishes or
activates the candidate.

Send stdout through a **byte-preserving** pipe or redirection to a fresh
destination. Terminal output is refused. Successful stdout is only the
canonical `.parts` bytes, with no newline, JSON or digest preamble. A
shell may create or truncate its redirection destination before Wang starts;
Wang does not open or write an output path itself. Discard a failed or partial
stream. After success compute SHA-256 over the exact received bytes and
retain the pin separately for any later explicit publication. Export does
not prepare new assets, prove payload availability, remove an old version,
or promise crash/power-loss recovery.

### Publish an externally prepared candidate from the CLI (Windows x64 MSVC)

    wang resource-partition-revision --source-root C:\Game\ReleaseInputs --candidate next.parts --store C:\Game\ResourceStore --namespace studio.game --parent-sha256 <parent-SHA256> --candidate-sha256 <candidate-SHA256> --partition-id <partition-ID>

Keep the parent and candidate SHA-256 pins independently; both require 64
lowercase hexadecimal digits. The stable partition ID requires 32 lowercase
hexadecimal digits. Provide the already encoded candidate as one direct,
ordinary single-link file in a dedicated source directory physically disjoint
from the existing store. The CLI reads only bounded candidate index bytes; it
does not generate them. For example, a Rust resource pipeline can export the
encoded index returned by `prepare_local_resource_partition_update`, or use `resource-partition-candidate` as described above when the V2 receipt already exists.

A verified publication emits one JSON result with the parent pin, partition
ID, immutable candidate key and digest, and logical index byte counts. A
publication refusal writes no result to stdout. Identical existing candidates
add zero index bytes. Publication does not activate an index or promise crash
or power-loss recovery; this command is not an end-to-end CLI update workflow.

## Enroll a local partition index (Windows x64 MSVC)

    wang resource-partition-index --source-root C:\Game\Inputs --store C:\Game\ResourceStore --plan partitions.toml --plan-sha256 <independent-plan-SHA256> --namespace studio.game

Supply a direct UTF-8 TOML plan (up to 128 KiB) under the dedicated source
root. The independently retained hash must match the exact held plan before
store access. Entries are explicit, ordered, disjoint reserved intervals:

    version = 1
    namespace = "studio.game"
    [[partitions]]
    first = "00000000000000000000000000000000"
    last = "0fffffffffffffffffffffffffffffff"
    id = "01010101010101010101010101010101"
    receipt_sha256 = "<exact existing V2 child receipt SHA256>"
    root_sha256 = "<exact existing V1 child catalog root SHA256>"

Use lowercase 16-byte ID hex and 32-byte SHA-256 hex. Initial enrollment
checks all listed child receipts, roots and bounds, but no child payload.
The sole output leaf is `catalog/<index-sha256>.parts`, identical content
may reuse the same file, incompatible existing content is not overwritten.
The result gives the exact immutable key, digest and logical byte counts.
`open_local_resource_partition_index` reopens the exact independently
supplied digest without a writer lock or reading any child, and returns
verified top bytes and the typed directory. No directory scan, current
pointer, arbitrary output path, revision CLI, activation, GC or
power-loss guarantee is provided.

## Select an installed partition index in one process (Rust, Windows x64 MSVC)

`LocalPartitionSelection::open` opens an exact installed index digest in a
caller-owned reader at generation zero. `version()` returns the local
generation and digest. To switch that reader, pass both expected current
values to `select_revision`, with one stable partition ID and the independently
authorized digest of a distinct installed candidate. Under the same held
store and catalog, the method allows only the selected row's receipt and root
pins to change. It checks the selected prior and new receipt/root metadata
against their reserved bounds, without opening a writer, sibling or payload.

Only after verification succeeds does the reader select the candidate and
advance its local generation. Refusal leaves its old selection unchanged.
The subsequent `read_asset_range` still independently verifies the requested
data under the ordinary read budget; selection itself is not proof that any
shard payload is available. Other readers and older explicit pins are
unaffected. This Rust API has no CLI, on-disk current pointer, store-wide
activation, crash recovery, or semantic downgrade protection.

### Reopen an explicit selection in a fresh process (Rust, Windows x64 MSVC)

`export_receipt()` returns at most 305 bytes containing only a versioned wire
format, the namespace, the installed `.parts` SHA-256 and the local generation.
Retain the bytes and their digest separately in caller-owned trusted state.
`LocalPartitionSelection::reopen_from_receipt` requires that independently
retained receipt digest and the expected namespace before it opens the exact
store and installed top index. It takes no receipt path and does not write
files, take a writer lease, open children or payloads, search, or discover any
current version. A missing or altered top index fails; it never falls back.

The generation is restored for this reader's compare-and-select operations.
It is not a release sequence, a freshness claim, or evidence that older
receipts are no longer authorized. No crash recovery, atomic persistence,
rollback protection or payload availability is provided by this API. Do not
derive the expected digest from untrusted receipt bytes.

## Read one range from a persisted selection receipt (Windows x64 MSVC)

    wang resource-partition-read --store C:\Game\ResourceStore --namespace studio.game --selection-sha256 <independent-selection-SHA256> --asset <asset-ID> --offset 1 --length 3 --max-verify-bytes 6

A caller that used Rust's `LocalPartitionSelection::persist_checkpoint` can
retain the returned digest independently and use it after restart. Wang
opens only `catalog/<selection-sha256>.selection` in the named store, verifies
its digest and namespace, and reopens the exact installed `.parts` index with
fresh handles. It then verifies only the requested child and touched shard
within the same output and verification budgets as an ordinary partition read.
No bytes reach stdout before verification; there is no fallback on refusal.

This mode is exclusive with `--index-sha256` and the revision flags. It neither
creates a checkpoint nor chooses the most recent one. The caller owns pin
custody, release ordering and freshness. No active pointer, activation,
repair, crash recovery or rollback protection is implied.

## Read one range from a persisted partition index (Windows x64 MSVC)

    wang resource-partition-read --store C:\Game\ResourceStore --namespace studio.game --index-sha256 <independent-index-SHA256> --asset <asset-ID> --offset 1 --length 3 --max-verify-bytes 6

Use the exact independently retained `.parts` digest, not a filename or an
implicit current index. The command first checks every numeric argument as
canonical u64 and caps the output at 1 MiB. Within the same held store and
catalog it opens only the selected child receipt, root, page and payload.
The explicit payload budget must cover the complete touched shard before
that shard opens. A missing child, gap, wrong digest or insufficient budget
never probes a sibling or falls back, and writes no verified asset bytes.
On success stdout is exactly the requested raw bytes; pipe/output errors
remain separate from archive verification. No writer lock, store mutation,
activation or other-platform guarantee is implied.

## Optional chunk authentication primitives (Rust source)

The ordinary resource module exposes
`project_shards::pack::chunks::{produce_chunk_index, read_authenticated_range}`
as opt-in building blocks. A producer reads an exact ordinary shard once,
checks its pinned length, digest and EOF, and emits V1 hash tree nodes with a
bounded working buffer. Stage those nodes privately, discard them on error,
and admit the returned pin independently before use. The verifier reads
only the 64 KiB chunks touched by a range (or the shorter final chunk) and
requires the complete leaf-to-root sibling proof for each. It checks separate
payload and proof digest budgets before input access and returns no bytes
unless the whole requested range verifies, with a 1 MiB output cap.

`chunks::persisted::write_persisted_chunk_index` writes one fresh, empty
caller-owned stage and reopens the completed index on that same handle.
The fixed little-endian V1 header (104 bytes) binds shard length and SHA-256,
the independent tree pin, the fixed chunk size, and the derived node count.
The records are exactly 32-byte SHA-256 digests in compact binary-tree
postorder: real leaves and internal nodes, plus one node per maximal empty
tail subtree. There are no gaps or variable-width pointers.
`PersistedChunkIndex::open(handle, independent_pin)` verifies the canonical
header and exact file length; `read_range` reads the requested sibling
records directly under the same proof and payload budgets. It never loads a
full index or silently falls back. `chunk_index_leaf` is a canonical immutable
name for callers, not a locator or an authority. A failed writer leaves only
its caller-owned unapproved stage; discard it instead of installing it.

For an ordinary Win64 store, use the explicit Rust-only pair
`LocalPackStore::install_chunk_index` and
`LocalResourceReader::read_asset_range_with_chunk_index`. Installation
requires the exact independently pinned V2 receipt, a shard it lists, and
separate whole-shard and sidecar-stage byte ceilings. It produces one
immutable catalog leaf with no replace, reusing an existing leaf only if its
bytes are identical. The caller retains the returned proof pin through
trusted application state; the reader never adopts a pin from the sidecar.
The reader first confirms that the exact V2 root and selected page resolve
the nonempty range to that precise shard. It opens the single indexed
sidecar and at most one payload without a writer lease, retrieving only the
requested proof records and chunks. Any refusal yields no data and never
falls back to the whole-shard reader.

### Explicit CLI installation and read (Windows x64 MSVC)

    wang resource-chunk-index --store C:\Game\ResourceStore --namespace studio.game --receipt-sha256 <independent-V2-pin> --shard-sha256 <expected-shard-SHA256> --shard-length 65539 --max-shard-bytes 65539 --max-index-bytes 200

The requested shard digest and length must already be named by the pinned V2
receipt. Supply both byte ceilings explicitly. On success stdout is one
`wang.resource-chunk-index.result/1` JSON row; data sizes are canonical decimal
strings. `exported_chunk_pin` is the candidate
`<shard-sha256>:<shard-length>:<index-root-sha256>` to verify and retain
independently through the operator's trusted handoff. It is not the complete
sidecar `index_sha256`, and stdout alone does not make it trusted. Reads do not
adopt a pin from this output or discover one in the store. Reinstalling exact
bytes reports zero newly published index bytes; a conflicting file is not
replaced.

    wang resource-read --store C:\Game\ResourceStore --namespace studio.game --receipt-sha256 <independent-V2-pin> --asset <asset-ID> --offset 65536 --length 3 --max-verify-bytes 3 --chunk-pin <independently-approved-chunk-pin> --max-proof-bytes 32

Both opt-in flags must be supplied together. In this mode the existing
`--max-verify-bytes` limits the touched payload chunk bytes (not output
length); `--max-proof-bytes` separately limits sibling digest bytes.
The exact range must be nonempty, at most 1 MiB, and the selected catalog page
must resolve to one shard. Successful stdout is only the complete verified
raw range. Missing/corrupt indexes, mismatched pins, budget refusal and
unsupported multi-shard pages yield no asset bytes and never fall back.
Without both flags, the existing whole-shard read is unchanged and no
sidecar is consulted.

### Chunk ranges from one pinned partition index or checkpoint (Windows x64 MSVC)

    wang resource-partition-read --store C:\Game\ResourceStore --namespace studio.game --index-sha256 <independent-parts-pin> --asset <asset-ID> --offset 65536 --length 3 --max-verify-bytes 3 --chunk-pin <independently-approved-chunk-pin> --max-proof-bytes 32

Alternatively use `--selection-sha256 <independent-selection-pin>` instead
of `--index-sha256` to reopen an exact persisted checkpoint. The pair of
chunk flags, 1 MiB nonempty output bound, and separate payload/proof budgets
are the same as for `resource-read`. The reopened pinned index supplies
only the selected child's V2 receipt; the separate chunk pin still must
identify that child's exact selected shard. No sibling, activation, or
whole-shard fallback is used. Chunk mode cannot be combined with
`--next-index-sha256` or `--revision-partition`; the existing revision
witness is a different route and is unchanged.

Existing V2 packing emits one shard per catalog page and never splits an
asset across physical shards. This opt-in does not implement cross-shard
assets, read a selection implicitly, or change V2, config or a current
pointer. No actual large-disk throughput, crash durability or production
qualification is claimed.

## Separate ordinary striped asset receipt (Win64 opt-in)

The Rust `prepare_local_striped_asset` route takes one direct ordinary source
file and 2–16 nonempty ordered stripe lengths and SHA-256 fingerprints. It
checks a stable namespace, exact single asset ID, the whole source byte cap,
the largest simultaneous stage cap and a conservative aggregate possible
publication cap before staging. It holds the exact source and disjoint store
identities, confirms the source length, all stripe hashes and EOF, and publishes
an immutable `.stripes` receipt only after its shard and sidecar objects are
available. Exact unchanged stripes at the same ordinal under an independently
pinned prior receipt are reverified and reused without rewriting them. These
are write savings, not skipped source reads or a throughput measurement.
A failure can leave bounded sealed unreachable objects, not replace an old
receipt. No current pointer or destructive cleanup is performed.

`LocalStripedAssetReader` requires the separately retained exact striped
receipt SHA-256 and expected namespace and asset ID. This versioned LE
receipt commits the canonical V1 multi-span page and its ordered shard and
proof pins. One nonempty read up to 1 MiB may cross physical stripe files
of that asset only. All ordered segments and exact summed rounded-chunk and
sibling-proof costs are checked before opening data or sidecars. Only touched
stripes are opened, one sidecar/payload pair at a time, and the entire result
is private until every proof verifies. There is no legacy or whole-shard
fallback. No cross-page/cross-asset semantics, V2 format migration,
power-loss durability or large-platform qualification is implied.

### Explicit striped CLI (Windows x64 MSVC)

Use `resource-striped-pack` and `resource-striped-read` only for this format.
Supply the plan inline: repeat `--stripe <sha256>:<length>` in source byte order
for 2–16 nonempty stripe entries. Digests and the 16-byte asset ID are lowercase
hex; lengths, offsets, and byte ceilings are canonical decimal u64. The
producer validates the plan before accessing input or the store. Give one
exact absolute source directory, one plain direct leaf, one absolute
provisioned store, a namespace and asset ID, and three explicit ceilings:
`--max-source-bytes` for source length, `--max-stage-bytes` for any live stage,
and `--max-publication-bytes` for all possible newly written payloads, proof
indexes and the receipt before reuse. `--prior-receipt-sha256` is optional and
is used only if supplied through the caller's independent custody.

Successful pack stdout is one `wang.resource-striped-pack.result/1` JSON row.
All byte counts are decimal strings. `exported_receipt_sha256` is a candidate
for independent approval and retention, not a trusted pointer or an
activation instruction. The reader accepts only an explicitly supplied
`--receipt-sha256`, expected namespace and asset, and separate
`--max-verify-bytes` (rounded touched chunks) and `--max-proof-bytes` (sibling
digests) ceilings. It does not discover or adopt any pin. Only successful
verification of every segment returns raw stdout; missing, malformed,
wrong-scope, corrupt or over-budget reads return no asset bytes. A pipe error
after verification is a separate output failure, not an integrity failure.

#### Tiny two-file A/B acceptance fixture

Use a fresh disposable, already provisioned private store (plain
`writer.lock`, `shards/`, `catalog/`) and a disjoint sibling source directory
on the same local fixed drive, never an existing game store. Set `$wang` to
the exact newly built Win64 CLI and `$src`, `$store` to those absolute paths.
The controlled fixture generator is the pin authority for this smoke:
retain A/B pins separately in the process; applications need their own
independent handoff. Use PowerShell 7, and write exact bytes with no newline.

```powershell
$PSNativeCommandUseErrorActionPreference = $false
$asset = '11111111111111111111111111111111'
$ns = 'studio.game'
$srcFile = Join-Path $src 'fixture.bin'
$a0 = 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad'
$peer = 'ade099751d2ea9f3393f0f32d20c6b980dd5d3b0989dea599b966ae0d3cd5a1e'
$b0 = '4c8a43980498636e9c1d1595fa5d115af7937c2422dfe68a2520a52b7a5fb4de'
$packArgs = @('--source-root', $src, '--source-leaf', 'fixture.bin',
  '--store', $store, '--namespace', $ns, '--asset', $asset,
  '--max-source-bytes', '7', '--max-stage-bytes', '512', '--max-publication-bytes', '1024')
[IO.File]::WriteAllBytes($srcFile, [Text.Encoding]::ASCII.GetBytes('abcXYZ'))
$row = @(& $wang resource-striped-pack @packArgs --stripe "${a0}:3" --stripe "${peer}:3")
if ($LASTEXITCODE -ne 0 -or $row.Count -ne 1) { throw 'striped A pack' }
$a = $row | ConvertFrom-Json

[IO.File]::WriteAllBytes($srcFile, [Text.Encoding]::ASCII.GetBytes('defgXYZ'))
$row = @(& $wang resource-striped-pack @packArgs --stripe "${b0}:4" --stripe "${peer}:3" --prior-receipt-sha256 $a.exported_receipt_sha256)
if ($LASTEXITCODE -ne 0 -or $row.Count -ne 1) { throw 'striped B pack' }
$b = $row | ConvertFrom-Json
if ($b.exported_receipt_sha256 -ceq $a.exported_receipt_sha256 -or
    $b.reused_stripes -ne 1 -or $b.newly_published_shard_bytes -cne '4') { throw 'striped A/B identity' }

$readArgs = @('--store', $store, '--namespace', $ns, '--asset', $asset,
  '--length', '4', '--max-proof-bytes', '0')
$got = @(& $wang resource-striped-read @readArgs --receipt-sha256 $a.exported_receipt_sha256 --offset 2 --max-verify-bytes 6)
if ($LASTEXITCODE -ne 0 -or $got.Count -ne 1 -or $got[0] -cne 'cXYZ') { throw 'striped A bytes' }
$got = @(& $wang resource-striped-read @readArgs --receipt-sha256 $b.exported_receipt_sha256 --offset 3 --max-verify-bytes 7)
if ($LASTEXITCODE -ne 0 -or $got.Count -ne 1 -or $got[0] -cne 'gXYZ') { throw 'striped B bytes' }
$got = @(& $wang resource-striped-read @readArgs --receipt-sha256 $b.exported_receipt_sha256 --offset 3 --max-verify-bytes 6)
if ($LASTEXITCODE -eq 0 -or $got.Count -ne 0) { throw 'striped budget did not refuse without stdout' }

# Deliberately corrupt only the second three-byte shard of this disposable fixture.
$peerFile = Join-Path $store "shards\$peer.bin"
[IO.File]::WriteAllBytes($peerFile, [Text.Encoding]::ASCII.GetBytes('X!Z'))
$got = @(& $wang resource-striped-read @readArgs --receipt-sha256 $b.exported_receipt_sha256 --offset 3 --max-verify-bytes 7)
if ($LASTEXITCODE -eq 0 -or $got.Count -ne 0) { throw 'striped corruption leaked stdout' }
```

Both examples touch two ordinary shard files; each is shorter than a chunk,
so the sibling proof budget is zero. For byte-exact raw capture use the
attached verifier's binary stdout capture. The held-handle Rust fixture also
checks exact unchanged peer file IDs and sidecar bytes across A/B. Preserve
receipts as required and clean only the owned fixture files and directories
after all processes exit. This does not test huge/sparse files, the OS cache,
other platforms, encrypted content, multi-asset or cross-page reads.
