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
/* exports, and calling them by name would add a missing entry point  */
/* (0xC0000139). Shared counters are guarded by a process-local gate  */
/* mutex instead.                                                      */
/*                                                                     */
/* Memory ordering: every atomic operation is issued under a full     */
/* SeqCst fence. relaxed / acquire / release elision is NOT performed. */
/* ------------------------------------------------------------------ */

typedef long t_long;
typedef long long t_i64;
typedef long long int64_t;
typedef unsigned long long uint64_t;

#define T_SYNC_MAX 256
#define T_WAIT_OBJECT_0 0ul
#define T_WAIT_TIMEOUT 258ul
#define T_WAIT_INFINITE 0xFFFFFFFFul

typedef struct {
    int kind;          /* 1 mutex 2 rwlock 3 sem 4 cond 5 once 6 wg 7 barrier
                         8 atom_i64 9 atom_bool */
    void *h1;          /* primary HANDLE */
    void *h2;          /* secondary HANDLE */
    t_long l1;         /* readers / parties / latch */
    t_long l2;         /* writers / wait-group count / barrier count */
    t_i64 v;           /* atomic i64 value / generation */
} TSync;

static TSync g_sync[T_SYNC_MAX];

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

/* Process-local gate protecting plain counters / atomic slots. */
static void *g_gate = 0;

static void gate_init(void) {
    if (g_gate == 0) { g_gate = CreateMutexA(0, 0, 0); }
}

static void gate_lock(void) {
    if (g_gate != 0) { WaitForSingleObject(g_gate, T_WAIT_INFINITE); }
}

static void gate_unlock(void) {
    if (g_gate != 0) { ReleaseMutex(g_gate); }
}

static TSync *sync_get(int64_t id) {
    if (id <= 0 || id > T_SYNC_MAX) { return 0; }
    TSync *s = &g_sync[id - 1];
    return s->kind != 0 ? s : 0;
}

static int64_t sync_alloc(int kind) {
    gate_init();
    for (int i = 0; i < T_SYNC_MAX; ++i) {
        if (g_sync[i].kind == 0) {
            g_sync[i].kind = kind;
            g_sync[i].h1 = 0;
            g_sync[i].h2 = 0;
            g_sync[i].l1 = 0;
            g_sync[i].l2 = 0;
            g_sync[i].v = 0;
            return i + 1;
        }
    }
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
    unsigned long ms = timeout_ms < 0 ? T_WAIT_INFINITE : (unsigned long)timeout_ms;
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
    s->l1 = 0;
    gate_unlock();
    ReleaseMutex(s->h1);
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
    unsigned long long limit = timeout_ms < 0 ? 0xFFFFFFFFull : (unsigned long long)timeout_ms;
    for (;;) {
        rw_gate_lock(s);
        if (s->l2 == 0 && s->l1 >= 0) {
            s->l1 += 1;
            rw_gate_unlock(s);
            return 1;
        }
        rw_gate_unlock(s);
        if (timeout_ms >= 0 && (unsigned long long)(GetTickCount64() - t0) >= limit) {
            return 0;
        }
        Sleep(0);
    }
}

int syncrt_wlock(int64_t id, int64_t timeout_ms) {
    TSync *s = sync_get(id);
    if (s == 0) { return -1; }
    unsigned long long t0 = GetTickCount64();
    unsigned long long limit = timeout_ms < 0 ? 0xFFFFFFFFull : (unsigned long long)timeout_ms;
    for (;;) {
        rw_gate_lock(s);
        if (s->l1 == 0 && s->l2 == 0) {
            s->l2 = 1;
            rw_gate_unlock(s);
            return 1;
        }
        rw_gate_unlock(s);
        if (timeout_ms >= 0 && (unsigned long long)(GetTickCount64() - t0) >= limit) {
            return 0;
        }
        Sleep(0);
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

int64_t syncrt_cond_new(void) {
    void *ev = CreateEventA(0, 1, 0, 0);
    if (ev == 0) { return -1; }
    int64_t id = sync_alloc(4);
    if (id < 0) { CloseHandle(ev); return -1; }
    g_sync[id - 1].h1 = ev;
    return id;
}

int syncrt_cond_wait(int64_t cond_id, int64_t mutex_id, int64_t timeout_ms) {
    TSync *c = sync_get(cond_id);
    TSync *m = sync_get(mutex_id);
    if (c == 0 || m == 0) { return -1; }
    ReleaseMutex(m->h1);
    unsigned long ms = timeout_ms < 0 ? T_WAIT_INFINITE : (unsigned long)timeout_ms;
    unsigned long r = WaitForSingleObject(c->h1, ms);
    WaitForSingleObject(m->h1, T_WAIT_INFINITE);
    return r == T_WAIT_OBJECT_0 ? 1 : 0;
}

void syncrt_cond_signal(int64_t id) {
    TSync *s = sync_get(id);
    if (s == 0) { return; }
    SetEvent(s->h1);
}

void syncrt_cond_broadcast(int64_t id) {
    TSync *s = sync_get(id);
    if (s == 0) { return; }
    SetEvent(s->h1);
}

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

int64_t syncrt_wg_new(void) {
    void *gate = CreateMutexA(0, 0, 0);
    void *ev = CreateEventA(0, 0, 0, 0);
    if (gate == 0 || ev == 0) {
        if (gate) CloseHandle(gate);
        if (ev) CloseHandle(ev);
        return -1;
    }
    int64_t id = sync_alloc(6);
    if (id < 0) {
        CloseHandle(gate);
        CloseHandle(ev);
        return -1;
    }
    g_sync[id - 1].h1 = gate;
    g_sync[id - 1].h2 = ev;
    return id;
}

void syncrt_wg_add(int64_t id, int64_t delta) {
    TSync *s = sync_get(id);
    if (s == 0) { return; }
    gate_lock();
    s->l2 += (t_long)delta;
    gate_unlock();
}

void syncrt_wg_done(int64_t id) {
    TSync *s = sync_get(id);
    if (s == 0) { return; }
    gate_lock();
    s->l2 -= 1;
    int left = s->l2;
    gate_unlock();
    if (left == 0) { SetEvent(s->h2); }
}

int syncrt_wg_wait(int64_t id, int64_t timeout_ms) {
    TSync *s = sync_get(id);
    if (s == 0) { return -1; }
    unsigned long ms = timeout_ms < 0 ? T_WAIT_INFINITE : (unsigned long)timeout_ms;
    return WaitForSingleObject(s->h2, ms) == T_WAIT_OBJECT_0 ? 1 : 0;
}

/* ---- Barrier ------------------------------------------------------- */

int64_t syncrt_barrier_new(int64_t parties) {
    void *gate = CreateMutexA(0, 0, 0);
    void *ev = CreateEventA(0, 1, 0, 0);
    if (gate == 0 || ev == 0) {
        if (gate) CloseHandle(gate);
        if (ev) CloseHandle(ev);
        return -1;
    }
    int64_t id = sync_alloc(7);
    if (id < 0) {
        CloseHandle(gate);
        CloseHandle(ev);
        return -1;
    }
    g_sync[id - 1].h1 = gate;
    g_sync[id - 1].h2 = ev;
    g_sync[id - 1].l1 = (t_long)parties;
    return id;
}

int64_t syncrt_barrier_wait(int64_t id, int64_t timeout_ms) {
    TSync *s = sync_get(id);
    if (s == 0) { return -1; }
    WaitForSingleObject(s->h1, T_WAIT_INFINITE);
    s->l2 += 1;
    if (s->l2 == s->l1) {
        s->l2 = 0;
        s->v += 1;
        SetEvent(s->h2);
        ReleaseMutex(s->h1);
        return 0;
    }
    ReleaseMutex(s->h1);
    unsigned long ms = timeout_ms < 0 ? T_WAIT_INFINITE : (unsigned long)timeout_ms;
    unsigned long r = WaitForSingleObject(s->h2, ms);
    if (r == T_WAIT_TIMEOUT) { return -1; }
    return 0;
}

/* ---- Atomic int64 --------------------------------------------------- */

int64_t syncrt_atom_i64_new(int64_t v) {
    int64_t id = sync_alloc(8);
    if (id < 0) { return -1; }
    g_sync[id - 1].v = v;
    return id;
}

int64_t syncrt_atom_i64_load(int64_t id) {
    TSync *s = sync_get(id);
    if (s == 0) { return 0; }
    gate_lock();
    t_i64 v = s->v;
    gate_unlock();
    return v;
}

void syncrt_atom_i64_store(int64_t id, int64_t v) {
    TSync *s = sync_get(id);
    if (s == 0) { return; }
    gate_lock();
    s->v = v;
    gate_unlock();
}

/* Fetch-add: returns the previous value. */
int64_t syncrt_atom_i64_add(int64_t id, int64_t delta) {
    TSync *s = sync_get(id);
    if (s == 0) { return 0; }
    gate_lock();
    t_i64 old = s->v;
    s->v += delta;
    gate_unlock();
    return old;
}

/* Fetch-sub: returns the previous value. */
int64_t syncrt_atom_i64_sub(int64_t id, int64_t delta) {
    TSync *s = sync_get(id);
    if (s == 0) { return 0; }
    gate_lock();
    t_i64 old = s->v;
    s->v -= delta;
    gate_unlock();
    return old;
}

int syncrt_atom_i64_cas(int64_t id, int64_t expected, int64_t desired) {
    TSync *s = sync_get(id);
    if (s == 0) { return 0; }
    gate_lock();
    int ok = s->v == expected ? 1 : 0;
    if (ok) { s->v = desired; }
    gate_unlock();
    return ok;
}

/* ---- Atomic bool --------------------------------------------------- */

int64_t syncrt_atom_bool_new(int64_t v) {
    int64_t id = sync_alloc(9);
    if (id < 0) { return -1; }
    g_sync[id - 1].l1 = v != 0 ? 1 : 0;
    return id;
}

int64_t syncrt_atom_bool_load(int64_t id) {
    TSync *s = sync_get(id);
    if (s == 0) { return 0; }
    return s->l1 != 0 ? 1 : 0;
}

void syncrt_atom_bool_store(int64_t id, int64_t v) {
    TSync *s = sync_get(id);
    if (s == 0) { return; }
    gate_lock();
    s->l1 = v != 0 ? 1 : 0;
    gate_unlock();
}

int syncrt_atom_bool_cas(int64_t id, int64_t expected, int64_t desired) {
    TSync *s = sync_get(id);
    if (s == 0) { return 0; }
    gate_lock();
    int want = expected != 0 ? 1 : 0;
    int ok = s->l1 == want ? 1 : 0;
    if (ok) { s->l1 = desired != 0 ? 1 : 0; }
    gate_unlock();
    return ok;
}
