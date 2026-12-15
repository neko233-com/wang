# Windows loopback soak driver

This source-only driver does not build, fetch, install, schedule or authorize a release. It is inert without an independently approved profile, exact input and driver digests, and an explicit execution switch. No smoke, measured trial or qualification is claimed by the source donor.

## Freeze the producer separately

Prepare one local, immutable input directory with these names:

- pin.json: frozen candidate commit/tree and approved Windows machine/profile, detached from the observed measurements.
- wang.exe: the candidate Windows x64 CLI.
- player/host-fallback.exe: the candidate self-linked Windows x64 player made from the checked-in fallback fixture with the candidate Host DLL appended by the normal plugin-enabled build. There must be no wang_host.dll sibling.
- wang_host.dll: the exact original produced Host DLL bytes, only used as a reference by the driver.
- service.wanglib: the ordinary server-target ABI2 package from the same versioned fixture.

Before approving pin.json independently verify the actual clean candidate, stock CLI/Host and player/archive producer, concrete raw inputs and exact candidate fixture/stdlib source bytes. This driver checks the approved digests against pinned open files, exact archive source text, checked import edges and declared capability set, canonical open default policy, AMD64 PE types, and the exact actual WANGHOST trailer payload. It does not authenticate an arbitrary caller, replace a producer receipt, run Git, or discover trusted output by filename.

Pin JSON format is wang-windows-soak-input/1. Mandatory fields are machine, profile, commit, tree, fixture_sha, cli_sha, player_sha, host_sha, archive_sha, driver_support, source_sha, archive_paths, and archive_required, plus format. SHA-256 values use uppercase hexadecimal; commit/tree use lowercase hexadecimal. driver_support contains validator, observer and job_helper digests, referring respectively to scripts/windows-soak-evidence.ps1, scripts/support/windows-server-soak-observer.cs and scripts/verify-windows-resumable-tasks.ps1. source_sha names are main, fallback, manifest, server, framing and binary. fixture_sha is SHA-256 of UTF-8, no BOM, exact LF:
~~~text
main.wang=<approved main digest>
host-fallback.wang=<approved fallback digest>
wang.toml=<approved manifest digest>
~~~
archive_paths maps main/server/framing/binary to the exact authentic archive file names; main must be main.wang. archive_required is independently verified from the ordinary checked package/candidate, not copied from an untrusted result. The wire verifier requires the real four source nodes and four package edges from the versioned entry.

## Scope of a separately approved run

Run inside a fresh Windows x64 PowerShell 7.7+ supervisor using a new output name under an explicitly owned local RunParent outside the repository and input bank. Only two serial children are admitted, each suspended into its own kernel Job before resume. The existing tracked Job helper is reused by exact named function definitions, and PostStart is refused. The network destination is never supplied by an operator: an exact ready marker gives the OS-assigned IPv4 loopback port which is independently checked against the owned PID in the Windows TCP listener table. Before the first payload on each new socket, the observer authenticates the exact server-side established row from the socket IPv4 endpoint pair and owned PID. It retains that private socket and checks the same tuple before each payload. The observer checks the actual root image and process creation time by the process handle before resume and throughout. Files and socket I/O are bounded; no network name lookup, remote address, ambient endpoint, listener probe to an unowned/reassigned address, retry, or kill by name.

The hosted role must both contain the pinned DLL bytes and actually load exactly one matching wang_host.dll from its private extraction directory in the same owning PE. It must emit the genuine one-shot install greeting for this ABI2 package/entry. The two output pumps are independent: after READY the observer allows a bounded wait for the one exact stderr greeting and still checks complete logs at exit. The supplied DLL reference is never executed by the driver. The observed work is hosted interpreter business code; success is not a native AOT implementation of the service. The source VM runs the original fixture source through the pinned CLI.

Both roles measure a real normal 64-byte framed echo with fixed sequences and bytes, pretraffic zero connections, OS working set and exact root handle/thread counts. Each bucket, including warmup, records monotonic time, ordered independent sent/echo digests, each actual RTT, and p50/p95/p99. The driver never reconnects on failure or synthesizes a missed bucket. Actual drain must start with a live accepted peer, complete a final ordinary echo before voluntary peer closure, report no live connections or worker failures, and show no listener on the owned loopback port. Read the quiet OS counters while the root is still alive. The planned release flag then requires the actual root code zero, both pipes at EOF, and bounded natural terminal Active0. The raw accounting snapshot immediately after the authoritative root wait is retained even if it is temporarily one. That snapshot never substitutes for terminal zero; forced cleanup is failure evidence only. Per-root monotonic limits apply even if a controller operation stalls: an independent timer uses only the owning Job's existing Stop method. Socket/pipe operations have their own deadlines, stdout/stderr raw each cap at 16 KiB and each role's incremental receipt trace caps at 32 MiB. Results bind the original input pin and all source/artifact digests; no unrelated PIDs or endpoints are recorded.

- smoke-v1: three 2-second buckets per role, four actual requests per bucket. It writes smoke-only.json in a distinct format and never calls the qualification validator.
- trial-v1: three real one-minute buckets per role, four requests per bucket. The pure validator checks the separately typed trial receipt; it cannot qualify.
- qualification-v1: 4,320 consecutive real one-minute buckets per role, 600 requests per bucket; modes are serial. The pure validator checks the nominal full window, post-warmup medians, thresholds and lifecycle. Both real 72-hour roles are needed; no shortened run, preloaded samples or timer-only proof substitutes for them.

Any unsupported identity, mixed provenance, timeout, output, abnormal cleanup, or threshold mismatch fails closed. No result proves overall Windows readiness, product stability, unload, a cross-platform path, or isolated MSI installation. Reserving a real measurement window, authenticating the producer, reviewing this source and approving any launch remain separate prerequisites.

## Held-process diagnostics and optional offline custody check

Admission and subsequent observations use the one Process-owned SafeProcessHandle acquired before resume, not a lookup by PID. The admission snapshot records native PID, image, raw Int64 FILETIME, nonwaiting kernel signal state and the managed exit view. A health identity veto retains the four originally evaluated values independently: managed HasExited, active process count, exact private Job membership and creation FILETIME. Extra observations on that same handle are timestamped separately as a follow-up, not substituted for the original decisions. No failed predicate is ignored or made retryable.

Root exit after an actual awaited service release, a spontaneous signal/code observed before any cleanup, and a signal/code observed after forced cleanup are separate fields. A code observed after a stopped Job does not certify a product exit. Source/file SHA and the ownership, exact one-active-root, network, timing and cleanup gates are otherwise unchanged.

A separate, opt-in diagnostic can be prepared before considering another service run: start a pinned local pwsh script suspended into the same nested owning Job arrangement. The child prints one fixed parked marker and blocks on its redirected stdin, holding no socket, then accepts the one expected input line and exits. Observe the original handle while suspended and parked, allow one bounded release, then prove natural zero and both actual EOFs. Use a new private receipt and a short time budget; do not start the Wang source VM, PE or workload, open a socket, or promote this proposed custody check into smoke evidence. This probe is not wired into this driver and has not been run.
