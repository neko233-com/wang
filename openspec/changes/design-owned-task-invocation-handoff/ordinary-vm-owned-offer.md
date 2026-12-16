# Ordinary VM capture preparation

On native-threaded VM execution, evaluated direct Arc and CancellationToken
worker arguments transfer the claim already owned by their Value into
the SendValue snapshot, in source order and against the same capture
budget. Nested containers still use the original bounded copy and
ancestor checks; no borrowed, erased or unsupported carrier gains
admission. Capture preparation does not mint a Task slot, scheduler work
or reservation. A later capture refusal drops exactly the arguments
already initialized plus evaluated arguments not yet staged, without
modifying surviving caller aliases.

An unavailable object borrow now refuses with a normal diagnostic, not
a RefCell panic. A valid passed LaunchWith wrapper need not stay alive
next to the independently pinned cancellation flag after preparation.
The original queue refusal, worker start and worker initialization use
the same already-existing consuming handoff; the separately reviewed F3
terminal producer owns the result, not capture disposal. The source
and loaded archive paths share this ordinary VM code and retain their
existing admission/initialization limits. Wasm keeps its existing Value
queue, the private checked Arc routes keep their guards, and the native
AOT capture protocol and public registry/ABI do not change.

Focused new witness: ordinary_owned_offer_rolls_back_before_admission_when_later_handle_is_borrowed.
It stages a caller Arc and direct token before a final real Channel whose
object is already borrowed by the Rust host. It checks no reservation
or pool, disposed temporary claims, the exact unchanged caller Arc,
and the unchanged per-value cap. Existing queue-refusal and accepted
worker-start controls remain the separate runtime halves. No execution
has been claimed.
