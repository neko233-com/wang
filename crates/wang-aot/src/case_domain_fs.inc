/* Explicit, fresh freestanding CaseV1 test objects only. The generator
 * rejects non-leaves and any unproved context; no public mode switch.
 * One serial test root, multiple independently retiring packet workers.
 * Heap gate protects all membership and state, never held across writes,
 * disposal, waits, or callback dispatch. */
#if !defined(WANG_FS_OWNED_PACKET_V1)
#error "CaseV1 requires matching owned invocation packets"
#endif

enum { FS_CASE_IDLE, FS_CASE_INIT, FS_CASE_BODY, FS_CASE_CLOSING, FS_CASE_REPORTING, FS_CASE_STOPPED };
enum { FS_CASE_STOP = 86 };
static fs_dword fs_case_tls = 0xFFFFFFFFu;
static struct {
    fs_u64 epoch, rows, ordinal;
    int phase, fault;
    int failed, first_phase;
    fs_size_t length, saved;
    char primary[1024];
    fs_u64 until, retired;
    fs_size_t reservations;
    FsTaskRec *active;
} fs_case;

#if defined(WANG_TEST_CASE_EVENTS)
static void fs_case_before_failure(void);
static void fs_case_after_failure(void);
static void fs_case_success_drain(void);
#endif

static int fs_case_root_locked(void) {
    return fs_case_tls != 0xFFFFFFFFu && fs_case.epoch != 0 &&
        (fs_size_t)TlsGetValue(fs_case_tls) == fs_case.epoch && !fs_cur_task();
}

static int fs_case_open_locked(void) {
    return fs_case.phase == FS_CASE_INIT || fs_case.phase == FS_CASE_BODY;
}

static int fs_case_empty_locked(void) {
    return !fs_case.active && !fs_case.reservations;
}

/* Before ownership can leave the caller, acquire under the closing gate.
 * During a synchronous rejection the root itself is still on the stack. */
static fs_u64 fs_case_reserve(void) {
    fs_heap_enter();
    fs_u64 epoch = 0;
    if (fs_case_root_locked() && fs_case_open_locked() && !fs_case.fault &&
        fs_case.reservations != ~(fs_size_t)0) {
        ++fs_case.reservations;
        epoch = fs_case.epoch;
    }
    fs_heap_leave();
    return epoch;
}

static void fs_case_no_receipt(fs_u64 epoch) {
    fs_heap_enter();
    if (!epoch || epoch != fs_case.epoch || !fs_case.reservations) {
        fs_case.fault = 1;
    } else {
        --fs_case.reservations;
        fs_case.retired = GetTickCount64();
    }
    fs_heap_leave();
}

/* Caller proves a live reservation and any permitted parent before transfer. */
static void fs_case_attach_locked(FsTaskRec *t, fs_u64 epoch) {
    --fs_case.reservations;
    t->case_epoch = epoch;
    t->case_next = fs_case.active;
    t->case_link = &fs_case.active;
    if (t->case_next) t->case_next->case_link = &t->case_next;
    fs_case.active = t;
}

#if !defined(WANG_FS_CASE_LINKED_V2)
static int fs_case_bind_locked(FsTaskRec *t, fs_u64 epoch) {
    if (!epoch || epoch != fs_case.epoch || !fs_case.reservations || t->parent || t->detached || t->tok) {
        fs_case.fault = 1;
        return 0;
    }
    fs_case_attach_locked(t, epoch);
    if (!fs_case_open_locked() || fs_case.fault) {
        t->requested = 1;
        return 0;
    }
    return 1;
}
#endif

/* A V1 leaf has one synchronous disposition. In V2, release requires
 * both execution cleanup R and an exclusive terminal notification N. */
static void fs_case_retire_locked(FsTaskRec *t) {
#if defined(WANG_FS_CASE_LINKED_V2)
    if (!t->case_returned || !t->case_notified || t->case_claim || t->case_notify_next ||
        t->case_timer_pending || t->case_frame || t->case_target) {
        fs_case.fault = 1;
        return;
    }
#endif
    if (!t->case_epoch || t->case_epoch != fs_case.epoch ||
        !t->case_link || *t->case_link != t || !t->done || !t->body_finished ||
        t->parent || t->children || t->ctx || t->thread || t->waiters) {
        fs_case.fault = 1;
        return;
    }
    *t->case_link = t->case_next;
    if (t->case_next) t->case_next->case_link = t->case_link;
    t->case_next = 0;
    t->case_link = 0;
    t->case_epoch = 0;
    fs_case.retired = GetTickCount64();
}

static int fs_case_write(fs_dword stream, const char *p, fs_size_t n) {
    fs_handle h = GetStdHandle(stream);
    if (!p && n) return 0;
    while (n) {
        fs_dword chunk = n > 65536 ? 65536 : (fs_dword)n;
        fs_dword written = 0;
        if (!WriteFile(h, p, chunk, &written, 0) || !written || written > chunk) return 0;
        p += written;
        n -= written;
    }
    return 1;
}

#if defined(WANG_FS_CASE_LINKED_V2)
static void fs_case_unpark_locked(FsTaskRec *task, FsResume **discard);
static void fs_resume_discard_batch(FsResume *discard);
#endif

/* Only a matching synchronous root can seal. The pointer is valid now,
 * not after generated cleanup. Preserve byte length including embedded NUL;
 * retained prefix is evidence, never a substitute for the full diagnostic. */
static int fs_case_fail(const char *ptr, fs_size_t len) {
    fs_heap_enter();
    if (!fs_case_root_locked()) {
        fs_heap_leave();
        return 0;
    }
    if (!fs_case_open_locked()) {
        fs_heap_leave();
        return 1;
    }
    fs_u64 now = GetTickCount64();
    fs_case.until = now > ~(fs_u64)0 - 5000 ? ~(fs_u64)0 : now + 5000;
    fs_case.failed = 1;
    fs_case.first_phase = fs_case.phase;
    fs_case.phase = FS_CASE_CLOSING;
    fs_case.length = len;
    fs_case.saved = !ptr ? 0 : len < sizeof(fs_case.primary) ? len : sizeof(fs_case.primary) - 1;
    if (fs_case.saved) wang_memcpy(fs_case.primary, ptr, fs_case.saved);
    fs_case.primary[fs_case.saved] = 0;
#if defined(WANG_FS_CASE_LINKED_V2)
    int wake_timer = 0;
    FsResume *discard = 0;
#endif
    for (FsTaskRec *t = fs_case.active; t; t = t->case_next) {
        if (t->case_epoch != fs_case.epoch) { fs_case.fault = 1; continue; }
        t->requested = 1;
#if defined(WANG_FS_CASE_LINKED_V2)
        wake_timer |= t->case_timer_pending;
        if (t->case_frame) fs_case_unpark_locked(t, &discard);
#endif
    }
#if defined(WANG_FS_CASE_LINKED_V2)
    /* Wake the existing service, even for a cancelled non-head timer.
     * Never close the queue, shorten a due time or cancel a shared token. */
    if (wake_timer && (!fs_deadline_signal || !SetEvent(fs_deadline_signal))) fs_case.fault = 1;
#endif
    fs_heap_leave();
    if (!fs_case_write(FS_STD_ERROR, ptr, len) || !fs_case_write(FS_STD_ERROR, "\n", 1)) {
        fs_heap_enter();
        fs_case.fault = 1;
        fs_heap_leave();
    }
#if defined(WANG_FS_CASE_LINKED_V2)
    fs_resume_discard_batch(discard);
#endif
#if defined(WANG_TEST_CASE_EVENTS)
    fs_case_after_failure();
#endif
    return 1;
}

static int fs_case_failed(void) {
    fs_heap_enter();
    int failed = fs_case_root_locked() && (fs_case.failed || fs_case.fault);
    fs_heap_leave();
    return failed;
}

/* Only the generated main may emit a Stop. Live records remain valid for
 * late returns, but no late return can make this domain reusable. */
static fs_i32 fs_case_stop(const char *reason) {
    char count[24];
    fs_size_t n = 0;
    fs_heap_enter();
    fs_case.phase = FS_CASE_STOPPED;
    fs_u64 rows = fs_case.rows;
    fs_heap_leave();
    fs_format_u64(count, &n, sizeof(count), rows);
    fs_write_to(FS_STD_ERROR, "native: case stopped: ", 22);
    fs_write_to(FS_STD_ERROR, reason, wang_strlen(reason));
    fs_write_to(FS_STD_ERROR, "\n", 1);
    fs_write("\036wang-test-stop/1 ", sizeof("\036wang-test-stop/1 ") - 1);
    fs_write(count, n);
    fs_write(" ", 1);
    fs_write(reason, wang_strlen(reason));
    fs_write("\n", 1);
    return FS_CASE_STOP;
}

fs_i32 wang_case_begin_v1(fs_i64 ordinal) {
    fs_heap_enter();
    if (fs_case_tls == 0xFFFFFFFFu) fs_case_tls = TlsAlloc();
    if (ordinal < 0 || (fs_u64)ordinal != fs_case.rows || fs_case.phase != FS_CASE_IDLE ||
        !fs_case_empty_locked() || fs_case.fault || fs_case.epoch == ~(fs_u64)0 ||
        fs_case_tls == 0xFFFFFFFFu || TlsGetValue(fs_case_tls) || fs_cur_task() ||
        !TlsSetValue(fs_case_tls, (fs_ptr)(fs_size_t)(fs_case.epoch + 1))) {
        fs_heap_leave();
        return fs_case_stop("admission");
    }
    ++fs_case.epoch;
    fs_case.ordinal = (fs_u64)ordinal;
    fs_case.failed = fs_case.first_phase = 0;
    fs_case.saved = fs_case.length = fs_case.until = fs_case.retired = 0;
    fs_case.primary[0] = 0;
    fs_case.phase = FS_CASE_INIT;
    fs_heap_leave();
    return 0;
}

fs_i32 wang_case_run_v1(const char *name, void (*fn)(void)) {
    fs_heap_enter();
    if (!fs_case_root_locked() || fs_case.fault ||
        (fs_case.phase != FS_CASE_INIT && fs_case.phase != FS_CASE_CLOSING)) {
        fs_heap_leave();
        return fs_case_stop("entry");
    }
    int body = !fs_case.failed;
    if (body) fs_case.phase = FS_CASE_BODY;
    fs_heap_leave();
    if (body) fn();

    fs_heap_enter();
    fs_u64 root_return = GetTickCount64();
    int failed = fs_case.failed;
    int fault = fs_case.fault || !fs_case_root_locked();
    fs_heap_leave();
    if (!failed && !fault) {
#if defined(WANG_TEST_CASE_EVENTS)
        fs_case_success_drain();
#endif
        wang_task_drain();
    }

    int timeout = 0;
    for (;;) {
        fs_heap_enter();
        fault |= fs_case.fault || !fs_case_root_locked();
        int quiet = fs_case_empty_locked();
        if (failed) {
            timeout = root_return > fs_case.until || fs_case.retired > fs_case.until ||
                (!quiet && GetTickCount64() >= fs_case.until);
        } else if (!quiet) {
            fault = 1;  /* successful physical drain is not a domain proof */
        }
        if (quiet || timeout || fault) {
            if (!TlsSetValue(fs_case_tls, 0)) fault = 1;
            fs_case.phase = (timeout || fault) ? FS_CASE_STOPPED : FS_CASE_REPORTING;
            fs_heap_leave();
            break;
        }
        fs_heap_leave();
        Sleep(1);
    }
    if (failed || !fault) {
        if (!fs_case_write(FS_STD_OUTPUT, WANG_TEST_ROW, sizeof(WANG_TEST_ROW) - 1) ||
            !fs_case_write(FS_STD_OUTPUT, name, wang_strlen(name)) ||
            !fs_case_write(FS_STD_OUTPUT, failed ? " ... FAILED\n" : " ... ok\n", failed ? 12 : 8)) {
            return fs_case_stop("output");
        }
        fs_heap_enter();
        ++fs_case.rows;
        if (!timeout && !fault) fs_case.phase = FS_CASE_IDLE;
        fs_heap_leave();
    }
    if (fault || timeout) return fs_case_stop(timeout ? "deadline" : "integrity");
    return failed;
}
