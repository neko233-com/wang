/* ------------------------------------------------------------------ */
/* std.sync native runtime (Cranelift freestanding Windows x64)        */
/*                                                                     */
/* Mirror of the interpreter `sys.sync_*` backend. This file owns the */
/* native sync-object table and the plain Win32 operations; envelope    */
/* construction stays in `runtime_types.c` (t_sys_ok / t_sys_err).     */
/*                                                                     */
/* Freestanding: no <windows.h>. Every kernel32 symbol used below is  */
/* a real kernel32 export (HANDLE-based). The Interlocked* helpers are */
/* NOT referenced: on x64 those are compiler intrinsics, not DLL       */
/* exports. Non-atomic counters keep their process-local gate. Atomic */
/* int64/bool payloads instead use aligned C11 atomics, compiled with  */
/* the Windows MSVC C11 atomics flags for this translation unit only. */
/* ------------------------------------------------------------------ */

#include <stdatomic.h>
#include <stddef.h>
#include <stdint.h>

typedef long t_long;

#define T_SYNC_MAX 256
#define T_WAIT_OBJECT_0 0ul
#define T_WAIT_TIMEOUT 258ul
#define T_WAIT_INFINITE 0xFFFFFFFFul

typedef struct {
    int kind;          /* 1 mutex 2 rwlock 3 sem 4 cond 5 once 6 wg 7 barrier
                         8 atom_i64 9 atom_bool */
    void *h1;          /* primary HANDLE */
    void *h2;          /* secondary HANDLE */
    t_long l1;         /* readers / latch */
    t_long l2;         /* active writer */
    t_long rw_waiting; /* writers queued for admission, under the RW gate */
    // Published once by atomic creation; independent of the generic slot.
    atomic_int atom_kind;
    atomic_ullong atom_value;
} TSync;

static TSync g_sync[T_SYNC_MAX];
_Static_assert(sizeof(uint64_t) == sizeof(unsigned long long), "64-bit atomics required");
_Static_assert(_Alignof(TSync) >= 8 && offsetof(TSync, atom_value) % 8 == 0,
               "naturally aligned atomic payload required");

extern void *CreateMutexA(void *sec, int own, const char *name);
extern void *CreateSemaphoreA(void *sec, t_long init, t_long max, const char *name);
extern void *CreateEventA(void *sec, int manual, int state, const char *name);
extern int ReleaseMutex(void *h);
extern int ReleaseSemaphore(void *h, t_long n, t_long *prev);
extern int SetEvent(void *h);
extern unsigned long WaitForSingleObject(void *h, unsigned long ms);
extern int CloseHandle(void *h);
extern void Sleep(unsigned long ms);
extern unsigned long long GetTickCount64(void);
extern unsigned long GetCurrentThreadId(void);

/* Process-local gate protecting allocation and plain counters. */
static void *g_gate = 0;

extern void AcquireSRWLockExclusive(void *lock);
extern void ReleaseSRWLockExclusive(void *lock);
static void gate_lock(void) { AcquireSRWLockExclusive(&g_gate); }
static void gate_unlock(void) { ReleaseSRWLockExclusive(&g_gate); }

static TSync *sync_get(int64_t id) {
    if (id <= 0 || id > T_SYNC_MAX) { return 0; }
    TSync *s = &g_sync[id - 1];
    return s->kind != 0 ? s : 0;
}

static int64_t sync_alloc(int kind) {
    gate_lock();
    for (int i = 0; i < T_SYNC_MAX; ++i) {
        if (g_sync[i].kind == 0) {
            g_sync[i].kind = kind;
            g_sync[i].h1 = 0;
            g_sync[i].h2 = 0;
            g_sync[i].l1 = 0;
            g_sync[i].l2 = 0;
            g_sync[i].rw_waiting = 0;

            gate_unlock();
            return i + 1;
        }
    }
    gate_unlock();
    return -1;
}

/* ---- Mutex --------------------------------------------------------- */

int64_t syncrt_mutex_new(void) {
    void *h = CreateMutexA(0, 0, 0);
    if (h == 0) { return -1; }
    int64_t id = sync_alloc(1);
    if (id < 0) { CloseHandle(h); return -1; }
    g_sync[id - 1].h1 = h;
    return id;
}

int syncrt_mutex_lock(int64_t id, int64_t timeout_ms) {
    TSync *s = sync_get(id);
    if (s == 0) { return -1; }
    unsigned long tid = GetCurrentThreadId();
    gate_lock();
    if ((t_long)s->l1 == (t_long)tid) {
        /* Non-reentrant: the owner retrying must fail, not self-recurse. */
        gate_unlock();
        return 0;
    }
    gate_unlock();
    unsigned long ms = timeout_ms <= 0 ? 0 : timeout_ms >= T_WAIT_INFINITE ? T_WAIT_INFINITE - 1 : (unsigned long)timeout_ms;
    int acquired = WaitForSingleObject(s->h1, ms) == T_WAIT_OBJECT_0 ? 1 : 0;
    if (acquired) {
        gate_lock();
        s->l1 = (t_long)tid;
        gate_unlock();
    }
    return acquired;
}

void syncrt_mutex_unlock(int64_t id) {
    TSync *s = sync_get(id);
    if (s == 0) { return; }
    gate_lock();
    if (s->kind == 1 && (unsigned long)s->l1 == GetCurrentThreadId()) {
        s->l1 = 0;
        ReleaseMutex(s->h1);
    }
    gate_unlock();
}

/* ---- RwLock (gate-guarded counters) -------------------------------- */

int64_t syncrt_rwlock_new(void) {
    void *gate = CreateMutexA(0, 0, 0);
    if (gate == 0) { return -1; }
    int64_t id = sync_alloc(2);
    if (id < 0) { CloseHandle(gate); return -1; }
    g_sync[id - 1].h1 = gate;
    return id;
}

static void rw_gate_lock(TSync *s) {
    WaitForSingleObject(s->h1, T_WAIT_INFINITE);
}

static void rw_gate_unlock(TSync *s) {
    ReleaseMutex(s->h1);
}

int syncrt_rlock(int64_t id, int64_t timeout_ms) {
    TSync *s = sync_get(id);
    if (s == 0) { return -1; }
    unsigned long long t0 = GetTickCount64();
    unsigned long long limit = timeout_ms <= 0 ? 0 : (unsigned long long)timeout_ms;
    for (;;) {
        rw_gate_lock(s);
        if (s->l2 == 0 && s->rw_waiting == 0) {
            s->l1 += 1;
            rw_gate_unlock(s);
            return 1;
        }
        rw_gate_unlock(s);
        if (GetTickCount64() - t0 >= limit) {
            return 0;
        }
        Sleep(0);
    }
}

int syncrt_wlock(int64_t id, int64_t timeout_ms) {
    TSync *s = sync_get(id);
    if (s == 0) { return -1; }
    unsigned long long t0 = GetTickCount64();
    unsigned long long limit = timeout_ms <= 0 ? 0 : (unsigned long long)timeout_ms;
    rw_gate_lock(s);
    s->rw_waiting++;
    for (;;) {
        if (s->l1 == 0 && s->l2 == 0) {
            s->rw_waiting--;
            s->l2 = 1;
            rw_gate_unlock(s);
            return 1;
        }
        if (GetTickCount64() - t0 >= limit) {
            s->rw_waiting--;
            rw_gate_unlock(s);
            return 0;
        }
        rw_gate_unlock(s);
        Sleep(0);
        rw_gate_lock(s);
    }
}

void syncrt_runlock(int64_t id) {
    TSync *s = sync_get(id);
    if (s == 0) { return; }
    rw_gate_lock(s);
    if (s->l1 > 0) { s->l1 -= 1; }
    rw_gate_unlock(s);
}

void syncrt_wunlock(int64_t id) {
    TSync *s = sync_get(id);
    if (s == 0) { return; }
    rw_gate_lock(s);
    s->l2 = 0;
    rw_gate_unlock(s);
}

/* ---- Semaphore ----------------------------------------------------- */

int64_t syncrt_sem_new(int64_t permits) {
    void *h = CreateSemaphoreA(0, (t_long)permits, 0x7fffffff, 0);
    if (h == 0) { return -1; }
    int64_t id = sync_alloc(3);
    if (id < 0) { CloseHandle(h); return -1; }
    g_sync[id - 1].h1 = h;
    return id;
}

int syncrt_sem_acquire(int64_t id, int64_t timeout_ms) {
    TSync *s = sync_get(id);
    if (s == 0) { return -1; }
    unsigned long ms = timeout_ms < 0 ? T_WAIT_INFINITE : (unsigned long)timeout_ms;
    return WaitForSingleObject(s->h1, ms) == T_WAIT_OBJECT_0 ? 1 : 0;
}

void syncrt_sem_release(int64_t id, int64_t n) {
    TSync *s = sync_get(id);
    if (s == 0) { return; }
    ReleaseSemaphore(s->h1, (t_long)n, 0);
}

/* ---- Condition variable -------------------------------------------- */

typedef struct CondWaiter {
    struct CondWaiter *next;
    void *event;
    int notified;
} CondWaiter;

int64_t syncrt_cond_new(void) {
    return sync_alloc(4);
}

int syncrt_cond_wait(int64_t cond_id, int64_t mutex_id, int64_t timeout_ms) {
    TSync *c = sync_get(cond_id);
    TSync *m = sync_get(mutex_id);
    if (!c || c->kind != 4 || !m || m->kind != 1) return -1;
    CondWaiter waiter = {0, CreateEventA(0, 0, 0, 0), 0};
    if (!waiter.event) return -1;
    gate_lock();
    if ((unsigned long)m->l1 != GetCurrentThreadId()) {
        gate_unlock();
        CloseHandle(waiter.event);
        return -1;
    }
    waiter.next = (CondWaiter *)c->h1;
    c->h1 = &waiter;
    m->l1 = 0;
    ReleaseMutex(m->h1);
    gate_unlock();

    unsigned long ms = timeout_ms <= 0 ? 0 : timeout_ms >= T_WAIT_INFINITE ? T_WAIT_INFINITE - 1 : (unsigned long)timeout_ms;
    WaitForSingleObject(waiter.event, ms);
    gate_lock();
    CondWaiter *head = (CondWaiter *)c->h1;
    CondWaiter **link = &head;
    while (*link != &waiter) link = &(*link)->next;
    *link = waiter.next;
    c->h1 = head;
    gate_unlock();
    CloseHandle(waiter.event);
    if (WaitForSingleObject(m->h1, T_WAIT_INFINITE) != T_WAIT_OBJECT_0) return -1;
    gate_lock();
    m->l1 = (t_long)GetCurrentThreadId();
    gate_unlock();
    return waiter.notified;
}

static int cond_notify(int64_t id, int all) {
    TSync *s = sync_get(id);
    if (!s || s->kind != 4) return -1;
    gate_lock();
    for (CondWaiter *w = (CondWaiter *)s->h1; w; w = w->next) {
        if (w->notified) continue;
        w->notified = SetEvent(w->event);
        if (!all && w->notified) break;
    }
    gate_unlock();
    return 0;
}

int syncrt_cond_signal(int64_t id) { return cond_notify(id, 0); }
int syncrt_cond_broadcast(int64_t id) { return cond_notify(id, 1); }

/* ---- Once ---------------------------------------------------------- */

int64_t syncrt_once_new(void) {
    return sync_alloc(5);
}

int syncrt_once_enter(int64_t id) {
    TSync *s = sync_get(id);
    if (s == 0) { return -1; }
    gate_lock();
    if (s->l1 == 0) { s->l1 = 1; gate_unlock(); return 1; }
    gate_unlock();
    return 0;
}

int syncrt_once_done(int64_t id) {
    TSync *s = sync_get(id);
    if (s == 0) { return -1; }
    return s->l1 != 0 ? 1 : 0;
}

/* ---- WaitGroup ----------------------------------------------------- */

/* Use the same static SRW/CV representation as the barrier below. These
 * zero-initialized records share the existing, never-reused sync slot IDs;
 * the array adds no handles or admission capacity. */
typedef struct {
    void *lock;
    void *changed;
    uint64_t count;
} TWaitGroup;

static TWaitGroup g_wait_groups[T_SYNC_MAX];
extern void WakeAllConditionVariable(void *cv);
extern int SleepConditionVariableSRW(void *cv, void *lock, unsigned long ms, unsigned long flags);
extern unsigned long GetLastError(void);
#define T_ERROR_TIMEOUT 1460ul

static TWaitGroup *wg_get(int64_t id) {
    TSync *s = sync_get(id);
    if (s == 0 || s->kind != 6) { return 0; }
    return &g_wait_groups[id - 1];
}

int64_t syncrt_wg_new(void) {
    return sync_alloc(6);
}

void syncrt_wg_add(int64_t id, int64_t delta) {
    TWaitGroup *wg = wg_get(id);
    if (wg == 0) { return; }
    AcquireSRWLockExclusive(&wg->lock);
    /* Match the VM's wrapping AtomicI64 bits. Only zero is observable. */
    wg->count += (uint64_t)delta;
    if (wg->count == 0 && delta != 0) {
        WakeAllConditionVariable(&wg->changed);
    }
    ReleaseSRWLockExclusive(&wg->lock);
}

void syncrt_wg_done(int64_t id) {
    syncrt_wg_add(id, -1);
}

int syncrt_wg_wait(int64_t id, int64_t timeout_ms) {
    TWaitGroup *wg = wg_get(id);
    if (wg == 0) { return -1; }
    uint64_t start = GetTickCount64();
    uint64_t budget = timeout_ms > 0 ? (uint64_t)timeout_ms : 0;
    AcquireSRWLockExclusive(&wg->lock);
    while (wg->count != 0) {
        uint64_t elapsed = GetTickCount64() - start;
        if (elapsed >= budget) { break; }
        uint64_t left = budget - elapsed;
        unsigned long ms = left >= T_WAIT_INFINITE ? T_WAIT_INFINITE - 1 : (unsigned long)left;
        if (!SleepConditionVariableSRW(&wg->changed, &wg->lock, ms, 0)
                && GetLastError() != T_ERROR_TIMEOUT) {
            break;
        }
    }
    /* A wake is only a hint. Even at timeout, sample the protected count
     * after reacquiring the lock, without consuming another waiter's success. */
    int complete = wg->count == 0;
    ReleaseSRWLockExclusive(&wg->lock);
    return complete;
}

/* ---- Barrier ------------------------------------------------------- */

/* SRWLOCK_INIT and CONDITION_VARIABLE_INIT are zeroed pointer-sized slots.
 * Unlike a manual-reset event, a wakeup cannot release a later generation. */
typedef struct {
    void *lock;
    void *changed;
    int64_t parties;
    int64_t arrived;
    uint64_t generation;
} TBarrier;

static TBarrier g_barriers[T_SYNC_MAX];

int64_t syncrt_barrier_new(int64_t parties) {
    int64_t id = sync_alloc(7);
    if (id < 0) { return -1; }
    g_barriers[id - 1].parties = parties > 0 ? parties : 1;
    return id;
}

int64_t syncrt_barrier_wait(int64_t id, int64_t timeout_ms) {
    TSync *s = sync_get(id);
    if (s == 0 || s->kind != 7) { return -1; }
    TBarrier *b = &g_barriers[id - 1];
    uint64_t start = GetTickCount64();
    uint64_t budget = timeout_ms > 0 ? (uint64_t)timeout_ms : 0;
    AcquireSRWLockExclusive(&b->lock);
    uint64_t generation = b->generation;
    if (++b->arrived == b->parties) {
        b->arrived = 0;
        b->generation++;
        WakeAllConditionVariable(&b->changed);
    } else {
        while (b->generation == generation) {
            uint64_t elapsed = GetTickCount64() - start;
            if (elapsed >= budget) {
                b->arrived--;
                ReleaseSRWLockExclusive(&b->lock);
                return -1;
            }
            uint64_t left = budget - elapsed;
            unsigned long ms = left >= T_WAIT_INFINITE ? T_WAIT_INFINITE - 1 : (unsigned long)left;
            SleepConditionVariableSRW(&b->changed, &b->lock, ms, 0);
        }
    }
    ReleaseSRWLockExclusive(&b->lock);
    return 0;
}

/* ---- Ordered int64 and bool atomics ---------------------------------- */

static int64_t syncrt_atom_new(int kind, uint64_t initial) {
    int64_t id = sync_alloc(kind);
    if (id < 0) { return -1; }
    TSync *s = &g_sync[id - 1];
    atomic_store_explicit(&s->atom_value, initial, memory_order_relaxed);
    /* Handles are never reused. Publish the initialized payload only once. */
    atomic_store_explicit(&s->atom_kind, kind, memory_order_release);
    return id;
}

int64_t syncrt_atom_i64_new(int64_t v) {
    return syncrt_atom_new(8, (uint64_t)v);
}

int64_t syncrt_atom_bool_new(int64_t v) {
    return syncrt_atom_new(9, v != 0);
}

/* Runtime bridge has already checked the order against the operation.
 * Codes: relaxed 0, acquire 1, release 2, acq_rel 3, seq_cst 4. */
static memory_order syncrt_atom_order(int order) {
    switch (order) {
        case 0: return memory_order_relaxed;
        case 1: return memory_order_acquire;
        case 2: return memory_order_release;
        case 3: return memory_order_acq_rel;
        default: return memory_order_seq_cst;
    }
}

int syncrt_atom_ordered(int op, int64_t id, uint64_t a, uint64_t b,
                        int order, uint64_t *result) {
    if (id <= 0 || id > T_SYNC_MAX) { return 0; }
    TSync *s = &g_sync[id - 1];
    int is_bool = op >= 131;
    if (atomic_load_explicit(&s->atom_kind, memory_order_acquire) != (is_bool ? 9 : 8)) {
        return 0;
    }
    if (is_bool) {
        a = a != 0;
        b = b != 0;
    }
    memory_order requested = syncrt_atom_order(order);
    switch (op) {
        case 125: case 131:
            *result = atomic_load_explicit(&s->atom_value, requested);
            break;
        case 126: case 132:
            atomic_store_explicit(&s->atom_value, a, requested);
            break;
        case 127:
            *result = atomic_fetch_add_explicit(&s->atom_value, a, requested);
            break;
        case 128:
            *result = atomic_fetch_sub_explicit(&s->atom_value, a, requested);
            break;
        case 129: case 133: {
            memory_order failure = requested == memory_order_release ? memory_order_relaxed
                                 : requested == memory_order_acq_rel ? memory_order_acquire : requested;
            unsigned long long expected = a;
            *result = atomic_compare_exchange_strong_explicit(
                &s->atom_value, &expected, b, requested, failure);
            break;
        }
        default: return 0;
    }
    return 1;
}
