/* Test-only Win64 local overlapped read service. Nothing takes a caller
 * path or handle, and the endpoint names never leave this implementation. */
#define FS_LOCAL_IO_CAPACITY 32
#define FS_IO_PENDING 997u
#define FS_IO_ABORTED 995u
#define FS_IO_NOT_FOUND 1168u
#define FS_IO_CONTROL 2u
#define FS_IO_READ 1u
#define FS_IO_BAD_HANDLE ((fs_handle)(fs_size_t)-1)

typedef struct FsOverlapped {
    fs_u64 internal, high;
    fs_u32 offset, offset_high;
    fs_handle event;
} FsOverlapped;
_Static_assert(sizeof(FsOverlapped) == 32, "Win64 OVERLAPPED size");

extern fs_handle CreateNamedPipeA(const char *, fs_dword, fs_dword, fs_dword, fs_dword, fs_dword, fs_dword, fs_ptr);
extern fs_handle CreateFileA(const char *, fs_dword, fs_dword, fs_ptr, fs_dword, fs_dword, fs_handle);
extern fs_bool GetNamedPipeClientProcessId(fs_handle, fs_dword *);
extern fs_bool GetNamedPipeServerProcessId(fs_handle, fs_dword *);
extern fs_dword GetCurrentProcessId(void);
extern fs_handle GetCurrentProcess(void);
extern fs_bool DuplicateHandle(fs_handle, fs_handle, fs_handle, fs_handle *, fs_dword, fs_bool, fs_dword);
extern fs_bool ReadFile(fs_handle, fs_ptr, fs_dword, fs_dword *, fs_ptr);
extern fs_bool GetOverlappedResult(fs_handle, FsOverlapped *, fs_dword *, fs_bool);
extern fs_bool CancelIoEx(fs_handle, FsOverlapped *);
extern fs_handle CreateIoCompletionPort(fs_handle, fs_handle, fs_size_t, fs_dword);
extern fs_bool GetQueuedCompletionStatus(fs_handle, fs_dword *, fs_size_t *, FsOverlapped **, fs_dword);
extern fs_bool PostQueuedCompletionStatus(fs_handle, fs_dword, fs_size_t, FsOverlapped *);
extern fs_dword GetLastError(void);
extern fs_bool FreeLibrary(fs_handle);

typedef struct FsLocalEvidence {
    fs_dword status, bytes;
    int value; /* byte 0..255, or -1 for no published result */
    int was_pending;
} FsLocalEvidence;

typedef struct FsLocalRead {
    struct FsLocalRead *next;
    FsTaskRec *task;
    fs_handle read, write;
    FsOverlapped io; /* pinned together with byte until the packet is owned */
    FsLocalEvidence *evidence; /* test controller keeps this alive */
    unsigned char byte;
    int cancel_sent;
} FsLocalRead;
static FsLocalRead *fs_local_reads;
static unsigned fs_local_read_count;
static unsigned fs_local_owned_handles;

/* Counts exactly the owned handles, independent of unrelated lazy DLL and
 * synchronization objects that affect the global Windows handle inventory. */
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
        if (fs_local_owned_handles == 0 || !CloseHandle(handle)) ExitProcess(216);
        --fs_local_owned_handles;
        fs_heap_leave();
    }
}
/* Private fixture gate between OS packet acknowledgement and publication. */
static FsTaskRec *fs_local_hold_ack_task;
static fs_handle fs_local_acknowledged, fs_local_publish;

static int fs_local_pipe_open(FsLocalRead *request) {
    typedef long (*fs_random)(fs_handle, unsigned char *, unsigned long, unsigned long);
    fs_handle lib = LoadLibraryA("bcrypt.dll");
    if (lib == 0) return 0;
    fs_random rng = (fs_random)GetProcAddress(lib, "BCryptGenRandom");
    unsigned char nonce[16];
    int generated = rng != 0 && rng(0, nonce, sizeof(nonce), 2) == 0;
    if (!FreeLibrary(lib)) ExitProcess(217);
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
    fs_local_close_handle(request->write);
    fs_local_close_handle(request->read);
    wang_rt_free(request);
}

static void fs_local_io_cancel_pulse(void) { /* heap gate held */
    if (fs_local_io_port != 0
        && !PostQueuedCompletionStatus(fs_local_io_port, 0, FS_IO_CONTROL, 0)) ExitProcess(210);
}

static void fs_local_io_retire(FsLocalRead *request, fs_dword status, fs_dword bytes) {
    FsTaskRec *task = request->task;
    FsLocalEvidence *evidence = request->evidence;
    int value = status == 0 && bytes == 1 ? request->byte : -1;
    fs_local_pipe_free(request); /* the packet already acknowledged the kernel */
    FsResume *ready = 0;
    fs_heap_enter();
    if (fs_local_hold_ack_task == task) {
        fs_handle arrived = fs_local_acknowledged, release = fs_local_publish;
        fs_local_hold_ack_task = 0;
        fs_heap_leave();
        if (!SetEvent(arrived) || WaitForSingleObject(release, 5000) != 0) ExitProcess(214);
        fs_heap_enter();
    }
    int cancelled = fs_task_cancel_requested(task);
    if (value < 0 && (status != FS_IO_ABORTED || !cancelled)) task->body_failed = 1;
    evidence->status = status;
    evidence->bytes = bytes;
    evidence->value = cancelled || task->body_failed ? -1 : value;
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
    for (;;) {
        fs_dword bytes = 0;
        fs_size_t key = 0;
        FsOverlapped *io = 0;
        int ok = GetQueuedCompletionStatus(port, &bytes, &key, &io, 0xffffffffu);
        fs_dword status = ok ? 0 : GetLastError();
        fs_heap_enter();
        if (key == FS_IO_READ && io != 0) {
            FsLocalRead **link = &fs_local_reads;
            while (*link != 0 && &(*link)->io != io) link = &(*link)->next;
            if (*link == 0) ExitProcess(211); /* private proof, never free an unknown pointer */
            FsLocalRead *request = *link;
            *link = request->next;
            fs_heap_leave();
            fs_local_io_retire(request, status, bytes);
            fs_heap_enter();
        } else if (ok && key == FS_IO_CONTROL && io == 0) {
            for (FsLocalRead *request = fs_local_reads; request != 0; request = request->next) {
                if (!request->cancel_sent && fs_task_cancel_requested(request->task)) {
                    request->cancel_sent = 1;
                    if (!CancelIoEx(request->read, &request->io) && GetLastError() != FS_IO_NOT_FOUND)
                        ExitProcess(212);
                    /* NOT_FOUND can already have a kernel packet in flight. */
                }
            }
        } else {
            ExitProcess(213); /* this prototype does not publish ambiguous outcomes */
        }
        if (fs_local_reads == 0) {
            fs_local_close_handle(port);
            fs_local_io_port = 0;
            fs_heap_leave();
            return 0;
        }
        fs_heap_leave();
    }
}

static fs_i64 fs_local_read(FsLocalEvidence *evidence) {
    FsLocalRead *request = (FsLocalRead *)wang_rt_alloc(sizeof(*request));
    if (request == 0) return 0;
    wang_memset(request, 0, sizeof(*request));
    if (!fs_local_pipe_open(request)) {
        fs_local_pipe_free(request);
        return 0;
    }
    FsTaskRec *task = (FsTaskRec *)wang_rt_alloc(sizeof(*task));
    if (task == 0) {
        fs_local_pipe_free(request);
        return 0;
    }
    wang_memset(task, 0, sizeof(*task));
    request->task = task;
    request->evidence = evidence;
    fs_heap_enter();
    if (fs_local_read_count >= FS_LOCAL_IO_CAPACITY) goto refuse;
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
    if (CreateIoCompletionPort(request->read, fs_local_io_port, FS_IO_READ, 0) != fs_local_io_port) goto refuse;
    int inline_success = ReadFile(request->read, &request->byte, 1, 0, &request->io);
    if (!inline_success && GetLastError() != FS_IO_PENDING) goto refuse;
    evidence->was_pending = !inline_success;
    /* The heap gate prevents the packet from retiring an unpublished task. */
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
    if (fs_task_cancel_requested(task)) fs_local_io_cancel_pulse();
    fs_heap_leave();
    return (fs_i64)(fs_size_t)task;
refuse:
    fs_local_io_cancel_pulse();
    fs_heap_leave();
    fs_local_pipe_free(request);
    wang_rt_free(task);
    return 0;
}

/* Controller of the private fixture, not a Wang user/worker operation.
 * Only this controller waits for its overlapped single-byte write. */
static int fs_local_test_write(fs_i64 task_id, unsigned char byte) {
    fs_handle copy = 0, me = GetCurrentProcess();
    fs_heap_enter();
    FsLocalRead *request = fs_local_reads;
    while (request != 0 && request->task != (FsTaskRec *)(fs_size_t)task_id) request = request->next;
    int valid = request != 0 && DuplicateHandle(me, request->write, me, &copy, 0, 0, 2);
    if (valid) fs_local_own_handle(copy);
    fs_heap_leave();
    if (!valid) return 0;
    FsOverlapped io;
    wang_memset(&io, 0, sizeof(io));
    io.event = fs_local_own_handle(CreateEventA(0, 1, 0, 0));
    int ok = 0;
    if (io.event != 0) {
        ok = WriteFile(copy, &byte, 1, 0, &io);
        if (!ok && GetLastError() == FS_IO_PENDING) {
            fs_dword put = 0;
            ok = GetOverlappedResult(copy, &io, &put, 1) && put == 1;
        }
        fs_local_close_handle(io.event);
    }
    fs_local_close_handle(copy);
    return ok;
}
