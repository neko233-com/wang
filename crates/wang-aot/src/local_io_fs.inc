/* Test-only Windows x64 two-direction overlapped pipe. Callers cannot name
 * endpoints or provide a handle. Both operations share one task and reactor. */
#define FS_LOCAL_IO_CAPACITY 32
#define FS_IO_PENDING 997u
#define FS_IO_INCOMPLETE 996u
#define FS_IO_ABORTED 995u
#define FS_IO_NOT_FOUND 1168u
#define FS_IO_WAIT_TIMEOUT 258u
#define FS_IO_READ 1u
#define FS_IO_WRITE 2u
#define FS_IO_CONTROL 3u
#define FS_IO_BAD_HANDLE ((fs_handle)(fs_size_t)-1)

typedef struct FsOverlapped {
    fs_u64 internal, high;
    fs_u32 offset, offset_high;
    fs_handle event;
} FsOverlapped;
_Static_assert(sizeof(FsOverlapped) == 32 && _Alignof(FsOverlapped) == 8, "Win64 OVERLAPPED ABI");

extern fs_handle CreateNamedPipeA(const char *, fs_dword, fs_dword, fs_dword, fs_dword, fs_dword, fs_dword, fs_ptr);
extern fs_handle CreateFileA(const char *, fs_dword, fs_dword, fs_ptr, fs_dword, fs_dword, fs_handle);
extern fs_bool GetNamedPipeClientProcessId(fs_handle, fs_dword *);
extern fs_bool GetNamedPipeServerProcessId(fs_handle, fs_dword *);
extern fs_dword GetCurrentProcessId(void);
extern fs_handle GetCurrentProcess(void);
extern fs_bool ReadFile(fs_handle, fs_ptr, fs_dword, fs_dword *, fs_ptr);
extern fs_bool GetOverlappedResult(fs_handle, FsOverlapped *, fs_dword *, fs_bool);
extern fs_bool CancelIoEx(fs_handle, FsOverlapped *);
extern fs_handle CreateIoCompletionPort(fs_handle, fs_handle, fs_size_t, fs_dword);
extern fs_bool GetQueuedCompletionStatus(fs_handle, fs_dword *, fs_size_t *, FsOverlapped **, fs_dword);
extern fs_bool PostQueuedCompletionStatus(fs_handle, fs_dword, fs_size_t, FsOverlapped *);
extern fs_dword GetLastError(void);
extern fs_bool FreeLibrary(fs_handle);

enum FsIoReason { FS_IO_OK, FS_IO_CANCELLED, FS_IO_TIMEOUT, FS_IO_UNAVAILABLE, FS_IO_FAILED };
enum FsIoAck { FS_IO_NOT_SENT, FS_IO_QUEUED, FS_IO_LIVE, FS_IO_ACKNOWLEDGED };

typedef struct FsLocalEvidence {
    fs_dword status, bytes, write_status, write_bytes;
    int value; /* byte 0..255, or -1 for no published result */
    int was_pending;
    enum FsIoReason reason;
} FsLocalEvidence;

typedef struct FsLocalOp {
    FsOverlapped io;
    unsigned char byte;
    enum FsIoAck ack;
    int cancel_sent;
    fs_dword status, bytes;
} FsLocalOp;

typedef struct FsLocalRead {
    struct FsLocalRead *next;
    FsTaskRec *task;
    fs_handle read, write;
    FsLocalOp incoming, outgoing;
    fs_u64 deadline;
    enum FsIoReason stop;
    FsLocalEvidence *evidence; /* never passed to the kernel */
} FsLocalRead;

static FsLocalRead *fs_local_reads;
static unsigned fs_local_read_count, fs_local_starting, fs_local_owned_handles;
static unsigned fs_local_read_acks, fs_local_write_acks, fs_local_event_acks;
static int fs_local_recovering, fs_local_wake_posted;
/* Private fixture gate after both kernel acknowledgements and before Task publication. */
static FsTaskRec *fs_local_hold_ack_task;
static FsTaskRec *fs_local_fault_after_offer;
static fs_handle fs_local_acknowledged, fs_local_publish;

static fs_handle fs_local_own_handle(fs_handle handle) {
    if (handle != 0 && handle != FS_IO_BAD_HANDLE) {
        fs_heap_enter();
        ++fs_local_owned_handles;
        fs_heap_leave();
    }
    return handle;
}

static void fs_local_close_handle(fs_handle handle) {
    if (handle != 0 && handle != FS_IO_BAD_HANDLE) {
        fs_heap_enter();
        if (fs_local_owned_handles == 0 || !CloseHandle(handle)) fs_local_integrity_failure = 1;
        else --fs_local_owned_handles;
        fs_heap_leave();
    }
}

static int fs_local_pipe_open(FsLocalRead *request) {
    typedef long (*fs_random)(fs_handle, unsigned char *, unsigned long, unsigned long);
    fs_handle lib = LoadLibraryA("bcrypt.dll");
    if (lib == 0) return 0;
    fs_random rng = (fs_random)GetProcAddress(lib, "BCryptGenRandom");
    unsigned char nonce[16];
    int generated = rng != 0 && rng(0, nonce, sizeof(nonce), 2) == 0;
    if (!FreeLibrary(lib)) return 0;
    if (!generated) return 0;
    char name[64] = "\\\\.\\pipe\\wang-private-local-";
    static const char digits[] = "0123456789abcdef";
    fs_size_t n = wang_strlen(name);
    for (unsigned i = 0; i < sizeof(nonce); ++i) {
        name[n++] = digits[nonce[i] >> 4];
        name[n++] = digits[nonce[i] & 15u];
    }
    name[n] = '\0';
    /* Local-only + first instance + non-inheritable. Validate both peer
     * PIDs even if a different local client discovered the internal name. */
    request->read = fs_local_own_handle(CreateNamedPipeA(name, 1u | 0x40000000u | 0x00080000u,
                                                        8u, 1u, 4096u, 4096u, 0, 0));
    if (request->read == FS_IO_BAD_HANDLE) {
        request->read = 0;
        return 0;
    }
    request->write = fs_local_own_handle(CreateFileA(name, 0x40000000u, 0, 0, 3, 0x40000000u, 0));
    if (request->write == FS_IO_BAD_HANDLE) {
        request->write = 0;
        return 0;
    }
    fs_dword peer = 0, owner = 0, expected = GetCurrentProcessId();
    return GetNamedPipeClientProcessId(request->read, &peer) && peer == expected
        && GetNamedPipeServerProcessId(request->write, &owner) && owner == expected;
}

static void fs_local_pipe_free(FsLocalRead *request) {
    fs_local_close_handle(request->outgoing.io.event);
    fs_local_close_handle(request->incoming.io.event);
    fs_local_close_handle(request->write);
    fs_local_close_handle(request->read);
    wang_rt_free(request);
}

static void fs_local_io_cancel_pulse(void) { /* heap gate held */
    if (fs_local_io_port != 0 && !fs_local_wake_posted && !fs_local_recovering) {
        if (PostQueuedCompletionStatus(fs_local_io_port, 0, FS_IO_CONTROL, 0)) fs_local_wake_posted = 1;
        else fs_local_recovering = 1; /* finite dequeue wait will observe this */
    }
}

static int fs_local_submit(FsLocalOp *op, fs_handle handle, int read, int *was_pending) {
    if (op->ack != FS_IO_QUEUED) return 1;
    int ok = read
        ? ReadFile(handle, &op->byte, 1, 0, &op->io)
        : WriteFile(handle, &op->byte, 1, 0, &op->io);
    if (!ok) {
        fs_dword status = GetLastError();
        if (status != FS_IO_PENDING) {
            op->status = status;
            op->ack = FS_IO_ACKNOWLEDGED; /* rejected, never owned by the kernel */
            return 0;
        }
    }
    if (was_pending != 0) *was_pending = !ok;
    op->ack = FS_IO_LIVE;
    return 1;
}

static int fs_local_awaiting_ack(FsLocalOp *op) {
    return op->ack == FS_IO_QUEUED || op->ack == FS_IO_LIVE;
}

static int fs_local_terminal(FsLocalRead *request) {
    return !fs_local_awaiting_ack(&request->incoming) && !fs_local_awaiting_ack(&request->outgoing);
}

static void fs_local_cancel(FsLocalOp *op, fs_handle handle) {
    if (op->ack == FS_IO_QUEUED) op->ack = FS_IO_NOT_SENT;
    if (op->ack == FS_IO_LIVE && !op->cancel_sent
        && (CancelIoEx(handle, &op->io) || GetLastError() == FS_IO_NOT_FOUND)) {
        op->cancel_sent = 1; /* not an acknowledgement */
    }
}

static void fs_local_stop_if_due(FsLocalRead *request, fs_u64 now) {
    if (fs_task_cancel_requested(request->task)) request->stop = FS_IO_CANCELLED;
    else if (request->stop == FS_IO_OK) {
        if (fs_local_recovering) request->stop = FS_IO_UNAVAILABLE;
        else if (now >= request->deadline) request->stop = FS_IO_TIMEOUT;
    }
    if (request->stop != FS_IO_OK) {
        fs_local_cancel(&request->incoming, request->read);
        fs_local_cancel(&request->outgoing, request->write);
    }
}

static void fs_local_ack(FsLocalRead *request, FsLocalOp *op, fs_dword status, fs_dword bytes, int recovered) {
    op->status = status;
    op->bytes = bytes;
    op->ack = FS_IO_ACKNOWLEDGED;
    if (op == &request->incoming) ++fs_local_read_acks;
    else ++fs_local_write_acks;
    if (recovered) ++fs_local_event_acks;
    if ((status != 0 || bytes != 1) && request->stop == FS_IO_OK) request->stop = FS_IO_FAILED;
}

static void fs_local_recover(FsLocalRead *request, FsLocalOp *op, fs_handle handle) {
    if (op->ack != FS_IO_LIVE || WaitForSingleObject(op->io.event, 0) != 0) return;
    fs_dword bytes = 0;
    int ok = GetOverlappedResult(handle, &op->io, &bytes, 0);
    fs_dword status = ok ? 0 : GetLastError();
    if (status != FS_IO_INCOMPLETE) fs_local_ack(request, op, status, bytes, 1);
}

static void fs_local_io_retire(FsLocalRead *request) {
    FsTaskRec *task = request->task;
    FsLocalEvidence *evidence = request->evidence;
    FsLocalEvidence final = {0};
    final.was_pending = evidence->was_pending;
    final.status = request->incoming.status;
    final.bytes = request->incoming.bytes;
    final.write_status = request->outgoing.status;
    final.write_bytes = request->outgoing.bytes;
    final.reason = request->stop;
    final.value = -1;
    if (final.reason == FS_IO_OK) {
        if (request->incoming.ack == FS_IO_ACKNOWLEDGED && request->outgoing.ack == FS_IO_ACKNOWLEDGED
            && final.status == 0 && final.bytes == 1 && final.write_status == 0 && final.write_bytes == 1)
            final.value = request->incoming.byte;
        else final.reason = FS_IO_FAILED;
    }
    fs_local_pipe_free(request); /* no live kernel descriptor remains */
    FsResume *ready = 0;
    fs_heap_enter();
    if (fs_local_hold_ack_task == task) {
        fs_handle arrived = fs_local_acknowledged, release = fs_local_publish;
        fs_local_hold_ack_task = 0;
        fs_heap_leave();
        if (!SetEvent(arrived) || WaitForSingleObject(release, 5000) != 0) final.reason = FS_IO_UNAVAILABLE;
        fs_heap_enter();
    }
    if (fs_task_cancel_requested(task)) final.reason = FS_IO_CANCELLED;
    else if (final.reason != FS_IO_OK) task->body_failed = 1;
    if (final.reason != FS_IO_OK) final.value = -1;
    *evidence = final;
    fs_task_finish(task, &ready);
    fs_heap_leave();
    fs_dispatch_resumes(ready);
    fs_heap_enter();
    --fs_local_read_count;
    --fs_pending_workers;
    fs_heap_leave();
}

static fs_dword fs_local_io_run(fs_ptr raw) {
    fs_handle port = (fs_handle)raw;
    int port_closed = 0, packet = 0;
    fs_dword status = 0, bytes = 0;
    fs_size_t key = 0;
    FsOverlapped *io = 0;
    for (;;) {
        fs_heap_enter();
        if (packet && !fs_local_recovering) {
            if (io != 0 && (key == FS_IO_READ || key == FS_IO_WRITE)) {
                FsLocalRead *request = fs_local_reads;
                for (; request != 0; request = request->next) {
                    FsLocalOp *op = key == FS_IO_READ ? &request->incoming : &request->outgoing;
                    if (&op->io == io && op->ack == FS_IO_LIVE) {
                        fs_local_ack(request, op, status, bytes, 0);
                        break;
                    }
                }
                if (request == 0) fs_local_recovering = 1; /* unknown pointer is never dereferenced */
            } else if (io == 0 && status == 0 && key == FS_IO_CONTROL) {
                fs_local_wake_posted = 0;
            } else if (io != 0 || status != FS_IO_WAIT_TIMEOUT) {
                fs_local_recovering = 1;
            }
        }
        if (fs_local_recovering && !port_closed) {
            /* Never consume old port packets after falling back to kernel events. */
            fs_local_close_handle(port);
            port_closed = 1;
        }
        fs_u64 now = GetTickCount64();
        fs_dword wait = 250;
        FsLocalRead **ready = 0;
        int inject_fault = 0;
        for (FsLocalRead **link = &fs_local_reads; *link != 0; link = &(*link)->next) {
            FsLocalRead *request = *link;
            fs_local_stop_if_due(request, now);
            if (fs_local_recovering) {
                fs_local_recover(request, &request->incoming, request->read);
                fs_local_recover(request, &request->outgoing, request->write);
            } else if (request->stop == FS_IO_OK) {
                if (!fs_local_submit(&request->incoming, request->read, 1, &request->evidence->was_pending)
                    || !fs_local_submit(&request->outgoing, request->write, 0, 0)) {
                    request->stop = FS_IO_FAILED;
                    fs_local_stop_if_due(request, now);
                } else if (request->task == fs_local_fault_after_offer
                           && request->incoming.ack == FS_IO_LIVE && request->outgoing.ack == FS_IO_LIVE) {
                    inject_fault = 1;
                }
            }
            if (fs_local_terminal(request) && ready == 0) ready = link;
            if (request->stop == FS_IO_OK && request->deadline > now && request->deadline - now < wait)
                wait = (fs_dword)(request->deadline - now);
        }
        if (inject_fault) {
            fs_local_fault_after_offer = 0;
            fs_local_recovering = 1;
            fs_heap_leave();
            packet = 0;
            continue;
        }
        if (ready != 0) {
            FsLocalRead *request = *ready;
            *ready = request->next;
            fs_heap_leave();
            fs_local_io_retire(request);
            packet = 0;
            continue;
        }
        if (fs_local_reads == 0) {
            if (!port_closed) fs_local_close_handle(port);
            fs_local_io_port = 0;
            fs_local_wake_posted = 0;
            fs_local_recovering = 0;
            fs_local_fault_after_offer = 0;
            fs_heap_leave();
            return 0;
        }
        int recovering = fs_local_recovering;
        fs_heap_leave();
        if (recovering) {
            Sleep(1); /* only the shared reactor, fault retirement only */
            packet = 0;
            continue;
        }
        bytes = 0;
        key = 0;
        io = 0;
        int ok = GetQueuedCompletionStatus(port, &bytes, &key, &io, wait);
        status = ok ? 0 : GetLastError();
        packet = 1;
    }
}

static fs_i64 fs_local_read_until(FsLocalEvidence *evidence, fs_dword time_budget) {
    fs_heap_enter();
    if (fs_local_recovering || fs_local_integrity_failure
        || fs_local_read_count + fs_local_starting >= FS_LOCAL_IO_CAPACITY) {
        fs_heap_leave();
        return 0;
    }
    ++fs_local_starting;
    fs_heap_leave();
    FsLocalRead *request = (FsLocalRead *)wang_rt_alloc(sizeof(*request));
    if (request == 0) goto abandon;
    wang_memset(request, 0, sizeof(*request));
    if (!fs_local_pipe_open(request)) {
        fs_local_pipe_free(request);
        goto abandon;
    }
    request->incoming.io.event = fs_local_own_handle(CreateEventA(0, 1, 0, 0));
    request->outgoing.io.event = fs_local_own_handle(CreateEventA(0, 1, 0, 0));
    FsTaskRec *task = 0;
    if (request->incoming.io.event != 0 && request->outgoing.io.event != 0)
        task = (FsTaskRec *)wang_rt_alloc(sizeof(*task));
    if (task == 0) {
        fs_local_pipe_free(request);
        goto abandon;
    }
    wang_memset(task, 0, sizeof(*task));
    request->task = task;
    request->evidence = evidence;
    fs_heap_enter();
    --fs_local_starting;
    if (fs_local_recovering || fs_local_integrity_failure) goto refuse;
    if (fs_task_tls == 0xffffffffu) fs_task_tls = TlsAlloc();
    if (fs_task_tls == 0xffffffffu) goto refuse;
    if (fs_local_io_port == 0) {
        fs_local_io_join_stopped();
        fs_local_io_port = fs_local_own_handle(CreateIoCompletionPort(FS_IO_BAD_HANDLE, 0, 0, 1));
        if (fs_local_io_port == 0) goto refuse;
        fs_local_io_thread = fs_local_own_handle(CreateThread(0, 0, (fs_ptr)fs_local_io_run, fs_local_io_port, 0, 0));
        if (fs_local_io_thread == 0) {
            fs_local_close_handle(fs_local_io_port);
            fs_local_io_port = 0;
            goto refuse;
        }
    }
    if (CreateIoCompletionPort(request->read, fs_local_io_port, FS_IO_READ, 0) != fs_local_io_port
        || CreateIoCompletionPort(request->write, fs_local_io_port, FS_IO_WRITE, 0) != fs_local_io_port) goto refuse;
    request->deadline = GetTickCount64() + (time_budget > 30000u ? 30000u : time_budget);
    request->incoming.ack = FS_IO_QUEUED;
    /* No scoped record is visible before endpoints authenticate/associate
     * and the private queue accepts it. Only the reactor calls ReadFile. */
    FsTaskRec *parent = fs_cur_task();
    if (parent != 0 && !parent->detached) {
        task->parent = parent;
        ++parent->children;
    }
    task->registry_next = fs_task_registry;
    fs_task_registry = task;
    request->next = fs_local_reads;
    fs_local_reads = request;
    ++fs_local_read_count;
    ++fs_pending_workers;
    fs_local_io_cancel_pulse(); /* may replace the reactor's previous deadline */
    fs_heap_leave();
    return (fs_i64)(fs_size_t)task;
refuse:
    fs_local_io_cancel_pulse();
    fs_heap_leave();
    fs_local_pipe_free(request);
    wang_rt_free(task);
    return 0;
abandon:
    fs_heap_enter();
    --fs_local_starting;
    fs_heap_leave();
    return 0;
}

static fs_i64 fs_local_read(FsLocalEvidence *evidence) {
    return fs_local_read_until(evidence, 30000u);
}

static int fs_local_offer_locked(fs_i64 task_id, unsigned char byte) {
    if (fs_local_recovering || fs_local_integrity_failure) return 0;
    FsLocalRead *request = fs_local_reads;
    while (request != 0 && request->task != (FsTaskRec *)(fs_size_t)task_id) request = request->next;
    if (request == 0) return 0;
    fs_local_stop_if_due(request, GetTickCount64());
    if (request->stop != FS_IO_OK || request->outgoing.ack != FS_IO_NOT_SENT) return 0;
    request->outgoing.byte = byte;
    request->outgoing.ack = FS_IO_QUEUED;
    fs_local_io_cancel_pulse();
    return 1;
}

static int fs_local_offer(fs_i64 task_id, unsigned char byte) {
    fs_heap_enter();
    int offered = fs_local_offer_locked(task_id, byte);
    fs_heap_leave();
    return offered;
}

static int fs_local_test_offer_then_lose_port(fs_i64 task_id, unsigned char byte) {
    fs_heap_enter();
    int offered = fs_local_offer_locked(task_id, byte);
    if (offered) fs_local_fault_after_offer = (FsTaskRec *)(fs_size_t)task_id;
    fs_heap_leave();
    return offered;
}