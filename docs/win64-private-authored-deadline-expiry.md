# Private Win64 authored deadline expiry witness
This test-only native C role is separate from the Windows stock runtime, the W139
private authored role, and the W142 production-role corpus. Its intended authored
input is tests/fixtures/private-authored-deadline-expiry.wang. The C object does
not define main, pc0, or pc1: obtain those from the checked typed authored COFF
under the expiry-fixture symbol prefix. The expiry fixture is not a public mode.

The root waits at most five seconds on a separate manual-reset evidence event.
The first real worker may attest only after giving up its actual frame into the
sole exact dormant child link and after the actual timer is pending. The
root rechecks the same timer and frame, then takes the genuine expired observer
path by using zero observation budget. No synthetic time, handle, signal,
cancellation packet, or failed waiter substitutes successfully.

Witness success is exclusively rc1, empty stdout and E_TYPED_TASK_TIMEOUT plus
one LF on stderr, after the runtime accepted wait-and-close receipts for the
same initial worker and same timer thread/event/epoch; the timer and resume
owners are physically empty and the typed value was never staged. Timeout or
identity loss before retirement, including mere process exit, is not proof.
An independent bounded Windows Job must also observe the exact signed exit,
both pipe EOFs, and zero active members without forced cleanup.

The ignored link-only selector is
typed_deadline_fixture_tests::authored_deadline_expiry_links_measured_private_roles_without_running.
It rejects a normal capture (including 7), seals the exact 60000 capture under
the separate expiry namespace, refuses old object roles, and uses only the
two independently measured expiry runtime and stack inputs. It writes just one
fresh authored object and one PE and never executes it. Both namespaces are
also rejected when a genuine Production-authored object is paired with
foreign code. The expiry link reuses the checked final entry, full turn bytes,
and three actual relocated near-call assertions, and emits the measured entry RVA.

Separate validation is still pending: compile the exact C and standalone stack
roles, run the ignored linker once, then use an independent bounded Windows
Job for the one exact held PE. The Run gate must establish the executable entry,
all three fixture COFF paths, the actual Win64 imports and authored PC target
relocations, and the code-only timeout output. No C, ASM, Cargo, LinkOnly or PE
was run for this source-only donor.
