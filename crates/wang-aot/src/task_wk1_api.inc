/* WK1 internal signatures only. See docs/win64-private-task-kernel/design.md.
 * Include once after task_wk1_types.inc; definitions belong to ONE kernel and
 * ONE statically selected adapter. No exported function, dispatch table,
 * default implementation, header import, or callback through an untyped word.
 *
 * Lock rank: G -> Q (publish), G -> S (cancel pulse) only. Neither Q nor S
 * enters G; C never nests with them. For pair observation order two different
 * C by numeric address. No generated call, Arc drop or report under a gate.
 */

/* Kernel owns the existing registry, ancestry, pending, capacity, indexes
 * and publication. Only the G owner passes trusted record references here.
 * G-locked calls return holding G and may append only to the caller's batch. */
static int wk_cancel_requested_locked(const WkTask *task);
static WkRequest wk_request_locked(WkTask *task, WkBatch *batch);
static WkRequest wk_request_token_locked(WkI64 token, WkBatch *batch);
static void wk_arm_locked(WkFrame *frame, WkTask *target, WkBatch *batch);

/* The execution policy calls wk_run ONCE after taking the ready handoff,
 * without locks. The kernel crosses the publisher's G, verifies the work,
 * binds the worker and consumes delivery once. It alone invokes a typed
 * thunk, revokes the lease and chooses rearm vs discard. Serial uses its
 * own existing authenticated trampoline, never an ordinary TLS entry twice.
 * Drain only a concrete ordinary Join owner's original batch outside G.
 * FS timers own an independent posting slot and use the same fallible
 * terminal proof + v2 notification transfer. No void finish/flush. */
static void wk_run(WkWork work, WkI64 worker_id);
static WkStatus wk_should_stop(int *requested);

/* Platform preparation and queue transfer. init/prepare/unprepare are
 * lock-free at the call boundary; failed prepare owns no partial resources.
 * submit consumes prepared iff accepted. Rejection leaves no visible work
 * and requires caller unprepare outside G. A newly launched FS worker must
 * not touch its handle/registration before the G barrier; pool requires a
 * real consumer before publishing to Q. A parked frame is never submitted. */
static WkStatus wk_exec_init(void);
static WkStatus wk_exec_prepare(WkKind kind, WkPrepared *prepared);
static void wk_exec_unprepare(WkPrepared *prepared);
static WkSubmission wk_exec_submit_locked(WkWork work, WkPrepared *prepared);

/* enter validates an empty worker binding, sets it and reads it back.
 * Successful enter pairs with one leave. A failed enter rolls back its own
 * partial binding. leave invalidates open even on failure; report a pending
 * cancellation separately from TLS failure. Uncertain TLS bars reuse.
 * return_locked consumes the executor's physical handle, including on entry
 * refusal, never the kernel's logical ticket. It runs before re-exposure.
 * The pool's worker ID survives leave; it owns no per-task OS handle. */
static WkStatus wk_exec_enter(WkActivation *activation);
static WkStatus wk_exec_current(WkTask **current);
static WkI64 wk_exec_worker_id(void);
static WkStatus wk_exec_leave(WkActivation *activation, int *cancel_pending);
static WkStatus wk_exec_return_locked(WkWork work);

/* No Q held when taking G. A wait is entered and returned with the SAME
 * gate held (including timeout and fault); release/reacquire around FS
 * polling or wait atomically via the matching CV. Release all gates before
 * grow; recheck the predicate under its gate before waiting. The selector
 * path uses a version + CV, not a sleep interval. */
static void wk_exec_lock(WkWaitKey key);
static void wk_exec_unlock(WkWaitKey key);
static WkWait wk_exec_wait_locked(WkWaitKey key, WkU32 ms);
static WkStatus wk_exec_wake_locked(WkWaitKey key);
static WkStatus wk_exec_grow_before_block(void);

/* Adapter owns primitive storage, never token/cancel policy. G protects
 * cancellation/observation of same-mode tokens; no LONG-to-i64 punning.
 * Read/write requires a real nonzero borrowed token. */
static WkStatus wk_exec_token_new(WkI64 *token);
static int wk_exec_token_read_locked(WkI64 token);
static int wk_exec_token_set_locked(WkI64 token); /* 1 only for the first set */

/* Adapter allocates/initializes the complete empty ring and its wait
 * storage, rolling back on failure. Capacity is already clamped by the
 * kernel. abandon is ONLY for an unpublished allocation; Close is not free.
 * No gate at public-operation entry. The kernel returns a tag; the existing
 * route wrapper (not the executor) owns public error/value projection. */
static WkStatus wk_exec_channel_new(WkU32 capacity, WkChannel **channel);
static void wk_exec_channel_abandon(WkChannel *unpublished);
static WkChannelResult wk_send(WkChannel *channel, WkI64 value, int blocking);
static WkChannelResult wk_receive(WkChannel *channel, int blocking);
static WkStatus wk_close(WkChannel *channel);

/* No gate. Zero all bytes on success; out pointers on failure are null.
 * note stores a fixed-size diagnostic without allocation (safe under G);
 * report runs unlocked. Neither can publish or replace the first cause. */
static WkStatus wk_exec_alloc_zero(WkU64 bytes, void **out);
static void wk_exec_free(void *allocation);
static void wk_exec_note(WkStatus fault);
static void wk_exec_report(const char *bytes, WkU64 len);

#if defined(WANG_FREESTANDING)
/* No pool placeholder for these capabilities. The graph owns the ordered
 * queue and ticket. The adapter owns the monotonic source, one service and
 * auto-reset event. Service wait is unlocked on a borrowed live event.
 * Join under G is legal ONLY after permanent exit from G by that service. */
static WkU64 wk_clock_ms(void);
static fs_handle wk_service_event_locked(void); /* null iff no live generation */
static WkStatus wk_service_start_locked(void);
static WkStatus wk_service_pulse_locked(void);
static WkWait wk_service_wait(fs_handle event, WkU32 ms);
static WkStatus wk_service_stop_locked(void); /* service alone clears event, then leaves G forever */
static WkStatus wk_service_join_stopped_locked(void);
static void wk_deadline_cancel_pulse_locked(void); /* G, service owner only */
static void wk_deadline_run(void); /* service entry to kernel, no worker TLS */
static WkStatus wk_pulse_selectors(void); /* after releasing C, or G -> S */
#endif
