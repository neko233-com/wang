/* Native runtime for the Wang Cranelift AOT backend.
 *
 * The generated object owns control flow and calls these C helpers for
 * strings, printing and optional hot-plugin bootstrap. Keep this file
 * dependency-free so every target only needs a C compiler/linker driver.
 */
/* Fixed private layout shared with the generated continuation ABI. Targets
 * are authenticated captures; the immutable selector uses two bits per PC. */
#define WANG_RESUME_SITES 8
#define WANG_RESUME_CAPTURES 4
#define WANG_RESUME_SPILLS 12
#define WANG_RESUME_FRAME_SLOTS (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS + 2)
#define WANG_RESUME_SELECTOR_BITS (2 * WANG_RESUME_SITES)
#define WANG_RESUME_SLOT(layout, pc) (((layout) >> (2 * ((pc) - 1))) & 3u)
#define WANG_RESUME_TASK_MASK(layout) (((layout) >> WANG_RESUME_SELECTOR_BITS) & 15u)
#define WANG_RESUME_TRIP_BITS 4
#define WANG_RESUME_MAX_TRIPS 8
#define WANG_RESUME_TRIPS(layout) (((layout) >> (WANG_RESUME_SELECTOR_BITS + WANG_RESUME_CAPTURES)) & 15u)
#define WANG_RESUME_ALT_PC_SHIFT (WANG_RESUME_SELECTOR_BITS + WANG_RESUME_CAPTURES + WANG_RESUME_TRIP_BITS)
#define WANG_RESUME_ALT_PC(layout) (((layout) >> WANG_RESUME_ALT_PC_SHIFT) & 15u)
#define WANG_RESUME_ALT_SLOT_SHIFT (WANG_RESUME_ALT_PC_SHIFT + 4)
#define WANG_RESUME_ALT_SLOT(layout) (((layout) >> WANG_RESUME_ALT_SLOT_SHIFT) & 3u)
#define WANG_RESUME_SCHEDULE_SHIFT (WANG_RESUME_ALT_SLOT_SHIFT + 2)
#define WANG_RESUME_SCHEDULE(layout) (((layout) >> WANG_RESUME_SCHEDULE_SHIFT) & 255u)
#define WANG_RESUME_LAYOUT_BITS (WANG_RESUME_SCHEDULE_SHIFT + WANG_RESUME_MAX_TRIPS)
#define WANG_RESUME_PRODUCED_DEADLINE (1ull << WANG_RESUME_LAYOUT_BITS)
/* One checked local child; no arbitrary handle or function pointer enters
 * from Wang. The compiler owns the -1 leaf PC and the final two spill lanes. */
#define WANG_RESUME_PRODUCED_I32 (1ull << (WANG_RESUME_LAYOUT_BITS + 1))
/* Bit 40 selects private Unit delivery on an authenticated capture route.
 * No new scheduler, prologue, frame or spill lane. PC3 may select slot 2
 * or revisit slot 0, so the PC number alone never identifies a handle. */
#define WANG_RESUME_UNIT_FLAG (1ull << (WANG_RESUME_LAYOUT_BITS + 2))
/* A proved local duration uses the ordinary deadline protocol with a
 * nominal PC1 only. There is no captured Task selector or extra field. */
#define WANG_RESUME_UNIT_DEADLINE (WANG_RESUME_PRODUCED_DEADLINE | WANG_RESUME_UNIT_FLAG)
#define WANG_RESUME_CAPTURED_UNIT (WANG_RESUME_UNIT_FLAG | (1ull << WANG_RESUME_SELECTOR_BITS))
/* One awaited Task and a separate nested target. No PC2 selector. */
#define WANG_RESUME_UNIT_DRAIN (WANG_RESUME_UNIT_FLAG | (3ull << WANG_RESUME_SELECTOR_BITS))
#define WANG_RESUME_UNIT_PAIR (WANG_RESUME_UNIT_FLAG | (3ull << WANG_RESUME_SELECTOR_BITS) | (1ull << 2))
#define WANG_RESUME_UNIT_CHAIN (WANG_RESUME_UNIT_PAIR | (4ull << WANG_RESUME_SELECTOR_BITS) | (2ull << 4))
#define WANG_UNIT_CHAIN_EDGES ((1ull << 1) | (1ull << (WANG_RESUME_SITES + 2)))
/* PC1 selects PC2 or PC3, both jump to PC4. The Arc variant observes
 * slot zero again, so its low word equals the three-site chain. Only
 * the fourth-Task variant selects slot three and authenticates that bit. */
#define WANG_UNIT_SELECT_EDGES 0x00080806ull
#define WANG_UNIT_SELECT_OWNER WANG_RESUME_UNIT_CHAIN
#define WANG_UNIT_SELECT_LAST (WANG_RESUME_UNIT_CHAIN | (8ull << WANG_RESUME_SELECTOR_BITS) | (3ull << 6))
/* Consecutive decisions at PC1 and PC4. Only the owning graph has
 * the extra PC7->8 edge. Neither shape uses the single-Task code. */
#define WANG_UNIT_GRAPH_OWNER (WANG_RESUME_UNIT_FLAG | 0x70924ull)
#define WANG_UNIT_GRAPH_LAST (WANG_RESUME_UNIT_FLAG | 0xf3924ull)
#define WANG_UNIT_GRAPH_EDGES 0x0000404030080806ull
#define WANG_UNIT_GRAPH_OWNER_EDGES (WANG_UNIT_GRAPH_EDGES | (1ull << 55))
/* A nested decision is a distinct tuple. Only PC2 can enter its two
 * inner arms. Both return to PC5 before retiring lexical scalars. */
#define WANG_UNIT_NESTED_OWNER (WANG_RESUME_UNIT_FLAG | 0x70a24ull)
#define WANG_UNIT_NESTED_LAST (WANG_RESUME_UNIT_FLAG | 0xf0b24ull)
#define WANG_UNIT_NESTED_EDGES 0x0000404010100c22ull
#define WANG_UNIT_NESTED_OWNER_EDGES (WANG_UNIT_NESTED_EDGES | (1ull << 55))
/* Seven forward edges, PC1->2 through PC7->8; the last row is empty. */
#define WANG_UNIT_MAXIMUM_EDGES 0x0080402010080402ull
/* Admission only: codes 0..2 in bits 41..42 count captures after two
 * mandatory handles. Code 3 is one Task: eight sites, a scoped leaf,
 * or one unscoped external timer. Never a count of extra captures.
 * Bit 43 marks a non-null Arc at slot 2. In a pair the alternative at
 * slot 2 is a channel, with an optional non-null owner at slot 3. */
#define WANG_UNIT_EXTRA_SHIFT (WANG_RESUME_LAYOUT_BITS + 3)
#define WANG_UNIT_EXTRA_MASK (3ull << WANG_UNIT_EXTRA_SHIFT)
#define WANG_UNIT_SLOT2_ARC (1ull << (WANG_UNIT_EXTRA_SHIFT + 2))
#define WANG_UNIT_ADMISSION_BITS (WANG_UNIT_EXTRA_MASK | WANG_UNIT_SLOT2_ARC)
/* Admission only: a single Unit wait issued by a certified scoped parent.
 * Consume before decoding selectors, never store in an armed ticket. */
#define WANG_UNIT_SCOPED_CHILD (1ull << (WANG_UNIT_EXTRA_SHIFT + 3))
/* A proved break in one bounded Unit range. It alone never authorizes
 * root writes. Bits 46..47 are a closed private profile, not independent
 * flags: 00 immutable, 01 signed int32, 11 Arc-backed uint8. */
#define WANG_UNIT_GUARDED_BREAK (1ull << (WANG_UNIT_EXTRA_SHIFT + 4))
#define WANG_UNIT_WRITER_SHIFT (WANG_UNIT_EXTRA_SHIFT + 5)
#define WANG_UNIT_WRITER_MASK (3ull << WANG_UNIT_WRITER_SHIFT)
#define WANG_UNIT_I32_SUM (1ull << WANG_UNIT_WRITER_SHIFT)
#define WANG_UNIT_U8_SUM (3ull << WANG_UNIT_WRITER_SHIFT)
#define WANG_UNIT_RANGE_EDGES 0x602ull
/* Exact unguarded four-Task signed profile. Selectors 0,1,3 with
 * slot 2 replacing 1 on odd epochs. Zero packed schedule is parity. */
#define WANG_UNIT_PARITY (WANG_RESUME_UNIT_FLAG | WANG_UNIT_I32_SUM | 0x224f0034ull)
/* Same root, but explicit 0x03 chooses right twice then left twice. */
#define WANG_UNIT_SCHEDULED (WANG_RESUME_UNIT_FLAG | WANG_UNIT_I32_SUM | 0xe24f0034ull)
#define WANG_UNIT_TRIP_MASK (15ull << (WANG_RESUME_SELECTOR_BITS + WANG_RESUME_CAPTURES))
#define WANG_RESUME_I32_VALUE (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS - 2)
#define WANG_RESUME_I32_KIND (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS - 1)
enum { FS_CHILD_READY = 1, FS_CHILD_CANCELLED = 2, FS_CHILD_FAILED = 3 };
#define WANG_RESUME_DEADLINE_SLOT (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS - 1)
static int wang_resume_has_edge(unsigned long long edges, long long sites, long long from, long long to) {
    if (from < 1 || from > sites || to < from || to > sites) return 0;
    return (int)((edges >> ((from - 1) * WANG_RESUME_SITES + to - 1)) & 1u);
}

static int wang_resume_valid_plan(long long sites, unsigned long long layout, unsigned long long edges) {
    if (sites < 1 || sites > WANG_RESUME_SITES || (layout >> WANG_RESUME_LAYOUT_BITS)) return 0;
    if (WANG_RESUME_TRIPS(layout) > WANG_RESUME_MAX_TRIPS) return 0;
    unsigned alternate_pc = (unsigned)WANG_RESUME_ALT_PC(layout);
    unsigned alternate_slot = (unsigned)WANG_RESUME_ALT_SLOT(layout);
    unsigned schedule = (unsigned)WANG_RESUME_SCHEDULE(layout);
    if (alternate_pc == 1 || alternate_pc > (unsigned)sites
        || (!alternate_pc && (alternate_slot || schedule))) return 0;
    unsigned selectors = (unsigned)layout & ((1u << WANG_RESUME_SELECTOR_BITS) - 1);
    if (selectors >> (sites * 2)) return 0;
    unsigned mask = (unsigned)WANG_RESUME_TASK_MASK(layout);
    unsigned visited = 1;
    unsigned repeat_pc = 0;
    const unsigned columns = (1u << sites) - 1;
    for (long long pc = 1; pc <= WANG_RESUME_SITES; ++pc) {
        unsigned row = (unsigned)(edges >> ((pc - 1) * WANG_RESUME_SITES)) & ((1u << WANG_RESUME_SITES) - 1);
        if (pc > sites) {
            if (row) return 0;
            continue;
        }
        if (!(mask & (1u << WANG_RESUME_SLOT(selectors, pc)))) return 0;
        unsigned current = 1u << (pc - 1);
        if (row & current) {
            row &= ~current;
            if (repeat_pc || !row || WANG_RESUME_TRIPS(layout) == 0) return 0;
            repeat_pc = (unsigned)pc;
        }
        if (!(visited & current) || (row & ~(columns & ~((1u << pc) - 1)))) return 0;
        visited |= row;
    }
    if ((repeat_pc != 0) != (WANG_RESUME_TRIPS(layout) != 0)) return 0;
    if (alternate_pc) {
        unsigned trips = (unsigned)WANG_RESUME_TRIPS(layout);
        if (alternate_pc != repeat_pc || trips < 2) return 0;
        unsigned live = (1u << trips) - 1u;
        /* Zero is the existing parity descriptor. Explicit schedules visit
         * both captures and have no bits beyond the checked trip range. */
        if ((schedule & ~live) || schedule == live) return 0;
        if (!(mask & (1u << alternate_slot))
            || alternate_slot == WANG_RESUME_SLOT(layout, alternate_pc)) return 0;
    }
    return 1;
}

/* The repeat winner consumes one unit before deciding where to park; entry
 * has not consumed any units. No frame can be on both target lists. */
static unsigned wang_resume_selected_slot(unsigned long long layout, unsigned pc, unsigned remaining) {
    if (WANG_RESUME_ALT_PC(layout) == pc) {
        unsigned schedule = (unsigned)WANG_RESUME_SCHEDULE(layout);
        unsigned iteration = (unsigned)WANG_RESUME_TRIPS(layout) - 1u - remaining;
        if (((schedule ? schedule : 0xaau) >> iteration) & 1u) {
            return WANG_RESUME_ALT_SLOT(layout);
        }
    }
    return WANG_RESUME_SLOT(layout, pc);
}

static int wang_resume_distinct(unsigned long long layout, long long a0, long long a1,
                                long long a2, long long a3) {
    unsigned pc = (unsigned)WANG_RESUME_ALT_PC(layout);
    if (!pc) return 1;
    const long long captures[WANG_RESUME_CAPTURES] = {a0, a1, a2, a3};
    return captures[WANG_RESUME_SLOT(layout, pc)] != captures[WANG_RESUME_ALT_SLOT(layout)];
}

static int wang_resume_can_park(unsigned long long edges, long long sites, long long from,
                                long long to, unsigned *remaining) {
    if (!wang_resume_has_edge(edges, sites, from, to)) return 0;
    if (from == to) {
        if (*remaining == 0) return 0;
        --*remaining;
    }
    return 1;
}
#if defined(WANG_FREESTANDING)
/* Freestanding build for the in-tree PE linker: NO CRT headers, no libc
 * references. Only the Win32 kernel32 primitives listed below are imported.
 * This branch covers the hello-scale native subset; unused runtime surface is
 * defined as a no-op stub so the linker can resolve every declared symbol.
 */
typedef unsigned char fs_u8;
typedef unsigned int fs_u32;
typedef int fs_i32;
typedef long long fs_i64;
typedef unsigned long long fs_u64;
typedef fs_u64 fs_size_t;
typedef void *fs_ptr;
typedef const void *fs_cptr;
typedef void *fs_handle;
typedef unsigned long fs_dword;
typedef int fs_bool;

/* Minimal kernel32 prototypes (no <windows.h>). x64 calls ignore convention. */
extern fs_handle GetStdHandle(fs_dword nStdHandle);
extern fs_bool WriteFile(fs_handle h, fs_cptr buf, fs_dword len, fs_dword *written, fs_ptr overlapped);
extern fs_ptr VirtualAlloc(fs_ptr addr, fs_size_t size, fs_dword alloc_type, fs_dword protect);
extern fs_bool VirtualFree(fs_ptr addr, fs_size_t size, fs_dword free_type);
extern fs_dword GetEnvironmentVariableA(fs_cptr name, fs_ptr buf, fs_dword size);
extern fs_dword GetCurrentDirectoryA(fs_dword size, fs_ptr buf);
extern fs_bool DeleteFileA(fs_cptr name);
extern void GetSystemTimeAsFileTime(fs_ptr ft);
extern fs_bool QueryPerformanceCounter(fs_i64 *count);
extern fs_bool QueryPerformanceFrequency(fs_i64 *frequency);
extern void Sleep(fs_dword ms);
extern void ExitProcess(fs_u32 code);
extern fs_handle LoadLibraryA(fs_cptr name);
extern fs_ptr GetProcAddress(fs_handle module, fs_cptr name);

#define FS_STD_OUTPUT ((fs_dword)0xFFFFFFF5) /* -11 */
#define FS_STD_ERROR ((fs_dword)0xFFFFFFF4)  /* -12 */
#define FS_MEM_COMMIT 0x1000
#define FS_MEM_RESERVE 0x2000
#define FS_PAGE_READWRITE 4
#define FS_MEM_RELEASE 0x8000

static fs_ptr fs_arena = 0;
static fs_size_t fs_arena_len = 0;
static fs_size_t fs_arena_used = 0;

/* Runtime allocation statistics. Enabled by WANG_AOT_MEMSTATS=1; reported
 * once at process exit on stderr. Counters are process-global; the
 * freestanding model runs a single main thread (worker tasks are stubs). */
static fs_u64 fs_stat_alloc_n = 0;
static fs_u64 fs_stat_alloc_bytes = 0;
static fs_u64 fs_stat_free_n = 0;
static fs_u64 fs_stat_free_bytes = 0;
static fs_u64 fs_stat_cur = 0;
static fs_u64 fs_stat_peak = 0;

/* MSVC emits a reference to `_fltused` in any object that touches floating
 * point; the freestanding link has no CRT to supply the symbol, so define it
 * here. */
int _fltused = 0;

/* The PE linker normally synthesizes `__ImageBase` as the module-base anchor
 * for absolute/base relocations. The in-tree freestanding link has no linker
 * to emit it, so provide a defined symbol here; internal resolution binds the
 * reference to this address. */
char __ImageBase = 0;

/* `__chkstk`/`_chkstk` (the >4 KiB frame guard-page probe intrinsic) are
 * assembled from `chkstk.asm` and merged into the freestanding runtime
 * object at build time; see that file for the Win64 probe contract. */

static void fs_record_alloc(fs_size_t n) {
    fs_stat_alloc_n += 1;
    fs_stat_alloc_bytes += n;
    fs_stat_cur += n;
    if (fs_stat_peak < fs_stat_cur) {
        fs_stat_peak = fs_stat_cur;
    }
}

static void fs_record_free(fs_size_t n) {
    fs_stat_free_n += 1;
    fs_stat_free_bytes += n;
    if (fs_stat_cur >= n) {
        fs_stat_cur -= n;
    } else {
        fs_stat_cur = 0;
    }
}

/* Per-allocation header kept immediately before the payload. Freed blocks
 * are threaded onto a free-list so storage released when a concat reuses its
 * left operand can be handed back to a later allocation instead of being
 * retained in the bump arena forever. Objects (WangStr) and byte buffers are
 * kept on separate lists: their aligned payload sizes differ (24B struct vs
 * small byte buffers) and mixing them in one size-class bucket let a struct be
 * handed out for a buffer write (or vice versa), writing past the smaller
 * payload and corrupting the neighboring header. The header carries the kind
 * tag so `free` returns the block to the correct list. */
typedef struct FsHdr {
    fs_size_t size; /* aligned payload size */
    int kind;       /* 0 = WangStr object, 1 = byte buffer */
    struct FsHdr *next;
} FsHdr;

#define FS_FREELIST_CLASSES 5
static FsHdr *fs_obj_list = 0;
static FsHdr *fs_buf_list[FS_FREELIST_CLASSES] = {0};
static fs_size_t fs_bucket_max(int c);

static int fs_size_class(fs_size_t n) {
    if (n <= 32u) {
        return 0;
    }
    if (n <= 64u) {
        return 1;
    }
    if (n <= 128u) {
        return 2;
    }
    if (n <= 256u) {
        return 3;
    }
    return 4;
}

static fs_ptr fs_alloc_raw_unlocked(fs_size_t n, int kind) {
    n = (n + 15u) & ~(fs_size_t)15u;
    int c0 = fs_size_class(n);
    if (kind == 1 && c0 < FS_FREELIST_CLASSES - 1) {
        n = fs_bucket_max(c0);
    }
    FsHdr *h = 0;
    if (kind == 0) {
        h = fs_obj_list;
        if (h != 0) {
            fs_obj_list = h->next;
            fs_record_alloc(n);
            return (fs_ptr)(h + 1);
        }
    } else {
        int c = fs_size_class(n);
        h = fs_buf_list[c];
        if (h != 0) {
            fs_buf_list[c] = h->next;
            fs_record_alloc(n);
            return (fs_ptr)(h + 1);
        }
    }
    fs_size_t need = sizeof(FsHdr) + n;
    if (fs_arena_used + need > fs_arena_len) {
        fs_size_t want = fs_arena_len == 0 ? 65536u : fs_arena_len * 2u;
        while (want < fs_arena_used + need) {
            want *= 2u;
        }
        fs_ptr block = VirtualAlloc(0, want, FS_MEM_COMMIT | FS_MEM_RESERVE, FS_PAGE_READWRITE);
        if (block == 0) {
            return 0;
        }
        fs_arena = block;
        fs_arena_len = want;
        fs_arena_used = 0;
    }
    h = (FsHdr *)((fs_u8 *)fs_arena + fs_arena_used);
    fs_arena_used += need;
    h->size = n;
    h->kind = kind;
    h->next = 0;
    fs_record_alloc(need);
    return (fs_ptr)(h + 1);
}

static void fs_free_unlocked(fs_ptr ptr) {
    if (ptr == 0) {
        return;
    }
    FsHdr *h = ((FsHdr *)ptr) - 1;
    if (h->kind == 0) {
        h->next = fs_obj_list;
        fs_obj_list = h;
    } else {
        int c = fs_size_class(h->size);
        /* Bucket 4 holds unbounded large buffers; those are not recycled. */
        if (c < FS_FREELIST_CLASSES - 1) {
            h->next = fs_buf_list[c];
            fs_buf_list[c] = h;
        }
    }
    fs_record_free(sizeof(FsHdr) + h->size);
}

/* The bump arena + free lists are process-global state, so worker threads
 * (`wang func`) racing on allocation corrupted it and crashed on the second
 * tick. Serialize allocation with a kernel32 spin lock; the critical sections
 * here are a handful of pointer writes, so spinning beats a mutex. */
/* kernel32 exports the critical-section pair on x64 (the Interlocked*
 * intrinsics are inlined by MSVC and not exported, which is what tripped
 * STATUS_ENTRYPOINT_NOT_FOUND). 64 bytes covers RTL_CRITICAL_SECTION. */
extern void InitializeCriticalSection(fs_ptr cs);
extern void EnterCriticalSection(fs_ptr cs);
extern void LeaveCriticalSection(fs_ptr cs);

static fs_u64 fs_heap_cs[8];

static void fs_heap_enter(void) {
    static volatile fs_i32 ready = 0;
    if (ready == 0) {
        InitializeCriticalSection(fs_heap_cs);
        ready = 1;
    }
    EnterCriticalSection(fs_heap_cs);
}

static void fs_heap_leave(void) {
    LeaveCriticalSection(fs_heap_cs);
}

static fs_ptr fs_alloc_raw(fs_size_t n, int kind) {
    fs_heap_enter();
    fs_ptr p = fs_alloc_raw_unlocked(n, kind);
    fs_heap_leave();
    return p;
}

static void fs_free(fs_ptr ptr) {
    fs_heap_enter();
    fs_free_unlocked(ptr);
    fs_heap_leave();
}
/* Shared heap entry points used by runtime_types.c: the types-side strings
 * and containers allocate on the same free-list arena as the fs side, so
 * temporaries released back here are recycled by a later allocation instead
 * of being retained in a second bump arena forever. */
void *wang_rt_alloc(fs_size_t size) {
    return fs_alloc_raw(size, 1);
}

void wang_rt_free(void *ptr) {
    fs_free(ptr);
}

/* Release a string handle back to the shared free-list: a string owns two
 * blocks (the WangStr/TWangStr header and its separate byte buffer), so both
 * must be returned or the buffer leaks for every released temporary. Layout
 * on both sides is data@0, len@8, cap@16, so the first slot reads the buffer.
 * Container handles (WangObj/Seq/Map) must NOT go through this path. */
void wang_rt_free_str(void *ptr) {
    if (ptr == 0) {
        return;
    }
    char **slot = (char **)ptr;
    char *data = *slot;
    if (data != 0) {
        fs_free(data);
    }
    fs_free(ptr);
}


/* Payload size every recycled buffer in bucket `c` is trimmed up to: all
 * blocks in a bucket then share one size, so a reused block can never hand
 * out a payload smaller than the next allocation writes into. Bucket 4 has
 * no fixed max and is bump-only. */
static fs_size_t fs_bucket_max(int c) {
    switch (c) {
        case 0: return 32u;
        case 1: return 64u;
        case 2: return 128u;
        case 3: return 256u;
        default: return 0u;
    }
}

static void *wang_memcpy(void *dst, const void *src, fs_size_t n) {
    fs_u8 *d = (fs_u8 *)dst;
    const fs_u8 *s = (const fs_u8 *)src;
    for (fs_size_t i = 0; i < n; ++i) {
        d[i] = s[i];
    }
    return dst;
}

static void wang_memset(void *dst, int c, fs_size_t n) {
    fs_u8 *d = (fs_u8 *)dst;
    for (fs_size_t i = 0; i < n; ++i) {
        d[i] = (fs_u8)c;
    }
}

static fs_size_t wang_strlen(const char *s) {
    fs_size_t n = 0;
    while (s[n] != '\0') {
        ++n;
    }
    return n;
}

static void fs_write_to(fs_dword handle, const char *ptr, fs_size_t len) {
    if (ptr == 0 || len == 0) {
        return;
    }
    fs_handle h = GetStdHandle(handle);
    fs_dword written = 0;
    WriteFile(h, ptr, (fs_dword)len, &written, 0);
}

static void fs_write(const char *ptr, fs_size_t len) {
    fs_write_to(FS_STD_OUTPUT, ptr, len);
}

static void fs_format_u64(char *buf, fs_size_t *pos, fs_size_t cap, fs_u64 v) {
    char tmp[24];
    fs_size_t t = 0;
    if (v == 0) {
        tmp[t++] = '0';
    }
    while (v > 0 && t < sizeof(tmp)) {
        tmp[t++] = (char)('0' + (unsigned)(v % 10));
        v /= 10;
    }
    while (t > 0 && *pos < cap) {
        buf[(*pos)++] = tmp[--t];
    }
}

static void fs_report_memstats(void) {
    char buf[320];
    fs_size_t pos = 0;
    static const char *const kAllocN = "wang-memstats alloc_n=";
    static const char *const kAllocB = " alloc_bytes=";
    static const char *const kFreeN = " free_n=";
    static const char *const kFreeB = " free_bytes=";
    static const char *const kCur = " cur_bytes=";
    static const char *const kPeak = " peak_bytes=";
    for (const char *p = kAllocN; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_alloc_n);
    for (const char *p = kAllocB; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_alloc_bytes);
    for (const char *p = kFreeN; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_free_n);
    for (const char *p = kFreeB; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_free_bytes);
    for (const char *p = kCur; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_cur);
    for (const char *p = kPeak; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_peak);
    if (pos < sizeof(buf)) buf[pos++] = '\n';
    fs_write_to(FS_STD_ERROR, buf, pos);
}

typedef struct WangStr {
    char *data;
    fs_size_t len;
    fs_size_t cap; /* usable bytes in `data`, excluding the trailing NUL */
} WangStr;

#else
#define _CRT_SECURE_NO_WARNINGS 1
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#if defined(_WIN32)
#include <windows.h>
#include <fcntl.h>
#include <io.h>
#else
#include <pthread.h>
#include <stdatomic.h>
#include <time.h>
#include <unistd.h>
#include <dlfcn.h>
#endif

/* stdout/stderr are put in binary mode once so a literal `\n` reaches the
 * pipe/console as LF bytes instead of being translated to CRLF by the C
 * runtime text mode, matching the interpreter's raw-byte output. */
#if defined(_WIN32)
static int rt_std_mode_set = 0;
static void rt_set_std_binary(void) {
    if (rt_std_mode_set) {
        return;
    }
    rt_std_mode_set = 1;
    _setmode(_fileno(stdout), _O_BINARY);
    _setmode(_fileno(stderr), _O_BINARY);
}
#else
static void rt_set_std_binary(void) {}
#endif

typedef struct WangStr {
    char *data;
    size_t len;
    size_t cap; /* usable bytes in `data`, excluding the trailing NUL */
} WangStr;

/* Runtime allocation statistics (CRT branch). Reported at exit on stderr when
 * WANG_AOT_MEMSTATS=1. Counters are guarded by the runtime's own mutexes on
 * the channel/task paths; string values in the current single-threaded main
 * flow need no extra lock. */
static uint64_t rt_stat_alloc_n = 0;
static uint64_t rt_stat_alloc_bytes = 0;
static uint64_t rt_stat_free_n = 0;
static uint64_t rt_stat_free_bytes = 0;
static uint64_t rt_stat_cur = 0;
static uint64_t rt_stat_peak = 0;
static int rt_atexit_registered = 0;
static void rt_report_memstats(void);

static void rt_record_alloc(size_t n) {
    rt_stat_alloc_n += 1;
    rt_stat_alloc_bytes += n;
    rt_stat_cur += n;
    if (rt_stat_peak < rt_stat_cur) {
        rt_stat_peak = rt_stat_cur;
    }
    if (!rt_atexit_registered) {
        rt_atexit_registered = 1;
        atexit(rt_report_memstats);
    }
}

static void rt_record_free(size_t n) {
    rt_stat_free_n += 1;
    rt_stat_free_bytes += n;
    if (rt_stat_cur >= n) {
        rt_stat_cur -= n;
    } else {
        rt_stat_cur = 0;
    }
}

static void rt_report_memstats(void) {
    if (getenv("WANG_AOT_MEMSTATS") == NULL) {
        return;
    }
    fprintf(stderr,
            "wang-memstats alloc_n=%llu alloc_bytes=%llu free_n=%llu "
            "free_bytes=%llu cur_bytes=%llu peak_bytes=%llu\n",
            (unsigned long long)rt_stat_alloc_n,
            (unsigned long long)rt_stat_alloc_bytes,
            (unsigned long long)rt_stat_free_n,
            (unsigned long long)rt_stat_free_bytes,
            (unsigned long long)rt_stat_cur,
            (unsigned long long)rt_stat_peak);
}

#endif /* WANG_FREESTANDING */

/* Native pointer storage has independent ownership. Never put these buffers
 * on the Wang object free list, or dereference an untrusted address to find
 * an allocator header. Both runtime flavours use the same checks. */
#if defined(WANG_FREESTANDING)
typedef fs_size_t PtrSize;
typedef fs_i64 PtrInt;
extern fs_handle GetProcessHeap(void);
extern fs_ptr HeapAlloc(fs_handle heap, fs_dword flags, fs_size_t size);
extern fs_ptr HeapReAlloc(fs_handle heap, fs_dword flags, fs_ptr p, fs_size_t size);
extern fs_bool HeapFree(fs_handle heap, fs_dword flags, fs_ptr p);
extern fs_dword GetLastError(void);
extern fs_bool FreeLibrary(fs_handle module);
extern void AcquireSRWLockExclusive(fs_ptr lock);
extern void ReleaseSRWLockExclusive(fs_ptr lock);
static fs_ptr ptr_lock; /* SRWLOCK_INIT = 0; safe even on concurrent first use */
static void ptr_enter(void) { AcquireSRWLockExclusive(&ptr_lock); }
static void ptr_leave(void) { ReleaseSRWLockExclusive(&ptr_lock); }
static void *ptr_zero(PtrSize n) { return HeapAlloc(GetProcessHeap(), 8 /* HEAP_ZERO_MEMORY */, n); }
static void ptr_release(void *p) { HeapFree(GetProcessHeap(), 0, p); }
static void ptr_err_text(const char *s) { fs_write_to(FS_STD_ERROR, s, wang_strlen(s)); }
static void ptr_exit(void) { ExitProcess(1); }
#define ptr_copy wang_memcpy
#define ptr_strlen wang_strlen
#else
typedef size_t PtrSize;
typedef int64_t PtrInt;
#if defined(_WIN32)
static SRWLOCK ptr_lock = SRWLOCK_INIT;
static void ptr_enter(void) { AcquireSRWLockExclusive(&ptr_lock); }
static void ptr_leave(void) { ReleaseSRWLockExclusive(&ptr_lock); }
#else
static pthread_mutex_t ptr_lock = PTHREAD_MUTEX_INITIALIZER;
static void ptr_enter(void) { pthread_mutex_lock(&ptr_lock); }
static void ptr_leave(void) { pthread_mutex_unlock(&ptr_lock); }
#endif
static void *ptr_zero(PtrSize n) { return calloc(1, n); }
static void ptr_release(void *p) { free(p); }
static void ptr_err_text(const char *s) { fputs(s, stderr); }
static void ptr_exit(void) { exit(1); }
#define ptr_copy memcpy
#define ptr_strlen strlen
#endif

static void ptr_error(const char *message) {
    ptr_err_text("wang: ");
    ptr_err_text(message);
    ptr_err_text("\n");
    ptr_exit();
}

typedef struct PtrRange {
    PtrSize base, size;
} PtrRange;

/* Sorted live ranges: one cached hit for tight loops, otherwise O(log n).
 * The lock protects both the cache and the index. As with external calls,
 * users must coordinate freeing a buffer with other threads accessing it. */
static PtrRange *ptr_ranges;
static PtrSize ptr_count, ptr_capacity, ptr_recent;

static PtrSize ptr_upper(PtrSize address) {
    PtrSize lo = 0, hi = ptr_count;
    while (lo < hi) {
        PtrSize mid = lo + (hi - lo) / 2;
        if (ptr_ranges[mid].base <= address) lo = mid + 1;
        else hi = mid;
    }
    return lo;
}

/* Remaining accessible bytes, or the maximum size for unowned FFI memory. */
static PtrSize ptr_remaining(PtrSize address) {
    PtrSize i = ptr_recent;
    if (i >= ptr_count || address - ptr_ranges[i].base >= ptr_ranges[i].size) {
        i = ptr_upper(address);
        if (i == 0) return ~(PtrSize)0;
        --i;
        if (address - ptr_ranges[i].base >= ptr_ranges[i].size) return ~(PtrSize)0;
        ptr_recent = i;
    }
    return ptr_ranges[i].size - (address - ptr_ranges[i].base);
}

void wang_ptr_check(void *p, PtrSize size) {
    if (!p) ptr_error("ptr.access: null pointer dereference");
    ptr_enter();
    PtrSize left = ptr_remaining((PtrSize)p);
    ptr_leave();
    if (size > left) ptr_error("ptr.access: access out of bounds");
}

static int ptr_grow(void) {
    if (ptr_capacity > (~(PtrSize)0) / 2 / sizeof(PtrRange)) return 0;
    PtrSize cap = ptr_capacity ? ptr_capacity * 2 : 32;
    PtrSize bytes = cap * sizeof(PtrRange);
#if defined(WANG_FREESTANDING)
    void *next = ptr_ranges ? HeapReAlloc(GetProcessHeap(), 0, ptr_ranges, bytes) : ptr_zero(bytes);
#else
    void *next = realloc(ptr_ranges, bytes);
#endif
    if (!next) return 0;
    ptr_ranges = (PtrRange *)next;
    ptr_capacity = cap;
    return 1;
}

void *wang_ptr_alloc(PtrInt n) {
    if (n <= 0) ptr_error("ptr.alloc: size must be a positive integer");
    if ((unsigned long long)n > ((~(PtrSize)0 >> 1) - 15u)) ptr_error("ptr.alloc: out of memory");
    void *p = ptr_zero((PtrSize)n);
    if (!p) ptr_error("ptr.alloc: out of memory");
    ptr_enter();
    if (ptr_count == ptr_capacity && !ptr_grow()) {
        ptr_leave();
        ptr_release(p);
        ptr_error("ptr.alloc: out of memory");
        return 0;
    }
    PtrSize i = ptr_upper((PtrSize)p);
    for (PtrSize j = ptr_count; j > i; --j) ptr_ranges[j] = ptr_ranges[j - 1];
    ptr_ranges[i].base = (PtrSize)p;
    ptr_ranges[i].size = (PtrSize)n;
    ptr_recent = i;
    ++ptr_count;
    ptr_leave();
    return p;
}

void wang_ptr_free(void *p) {
    if (!p) ptr_error("ptr.free: null pointer");
    ptr_enter();
    PtrSize i = ptr_upper((PtrSize)p);
    if (!i || ptr_ranges[i-1].base != (PtrSize)p) {
        ptr_leave();
        ptr_error("ptr.free: pointer not owned by the allocator (double free or dangling)");
        return;
    }
    for (; i < ptr_count; ++i) ptr_ranges[i-1] = ptr_ranges[i];
    --ptr_count;
    ptr_leave();
    ptr_release(p);
}

void *wang_ptr_to_cstr(const WangStr *s) {
    PtrSize n = s ? s->len : 0;
    if (n >= (~(PtrSize)0 >> 1)) ptr_error("ptr.to_cstr: layout error");
    char *p = (char *)wang_ptr_alloc((PtrInt)(n + 1));
    if (n) ptr_copy(p, s->data, n);
    p[n] = 0;
    return p;
}

/* The interpreter reads at most 4096 bytes then uses from_utf8_lossy.
 * Stop earlier at the end of an owned buffer even when the NUL is missing. */
WangStr *wang_str_new(const char *ptr, PtrSize len);
WangStr *wang_ptr_read_cstr(const char *p) {
    if (!p) ptr_error("ptr.read_cstr: null pointer");
    char text[3 * 4096];
    PtrSize used = 0, i = 0;
    ptr_enter();
    PtrSize limit = ptr_remaining((PtrSize)p);
    if (limit > 4096) limit = 4096;
    const unsigned char *src = (const unsigned char *)p;
    while (i < limit && src[i]) {
        unsigned char c = src[i++];
        if (c < 128) {
            text[used++] = (char)c;
            continue;
        }
        int need = c < 0xc2 || c > 0xf4 ? -1 : c < 0xe0 ? 1 : c < 0xf0 ? 2 : 3;
        PtrSize start = i - 1;
        int lo = c == 0xe0 ? 0xa0 : c == 0xf0 ? 0x90 : 0x80;
        int hi = c == 0xed ? 0x9f : c == 0xf4 ? 0x8f : 0xbf;
        while (need > 0 && i < limit && src[i] >= lo && src[i] <= hi) {
            ++i;
            --need;
            lo = 0x80;
            hi = 0xbf;
        }
        if (!need) {
            while (start < i) text[used++] = p[start++];
        } else {
            text[used++] = (char)0xef;
            text[used++] = (char)0xbf;
            text[used++] = (char)0xbd;
        }
    }
    ptr_leave();
    WangStr *out = wang_str_new(text, used);
    if (!out) ptr_error("ptr.read_cstr: out of memory");
    return out;
}

/* UTF-16LE, at most 512 bytes like the VM. Snapshot only complete units,
 * without assuming alignment or reading past a terminator in foreign memory.
 * Each unit contributes at most 3 UTF-8 bytes (a pair produces 4 total). */
WangStr *wang_ptr_read_wide(const void *p) {
    if (!p) ptr_error("ptr.read_wide: null pointer");
    const unsigned char *src = (const unsigned char *)p;
    unsigned short w[256];
    PtrSize units = 0;
    ptr_enter();
    PtrSize limit = ptr_remaining((PtrSize)p) / 2;
    if (limit > 256) limit = 256;
    while (units < limit) {
        unsigned int u = src[2 * units] | (src[2 * units + 1] << 8);
        if (!u) break;
        w[units++] = (unsigned short)u;
    }
    ptr_leave();
    char text[3 * 256];
    PtrSize k = 0;
    for (PtrSize i = 0; i < units; i++) {
        unsigned short u = w[i];
        unsigned int cp;
        if (u >= 0xD800 && u <= 0xDBFF) {
            if (i + 1 < units && w[i + 1] >= 0xDC00 && w[i + 1] <= 0xDFFF) {
                cp = 0x10000 + (((unsigned int)(u - 0xD800)) << 10) + (w[i + 1] - 0xDC00);
                i++;
            } else {
                cp = 0xFFFD;
            }
        } else if (u >= 0xDC00 && u <= 0xDFFF) {
            cp = 0xFFFD;
        } else {
            cp = u;
        }
        if (cp <= 0x7Fu) {
            text[k++] = (char)cp;
        } else if (cp <= 0x7FFu) {
            text[k++] = (char)(0xC0 | (cp >> 6));
            text[k++] = (char)(0x80 | (cp & 0x3Fu));
        } else if (cp <= 0xFFFFu) {
            text[k++] = (char)(0xE0 | (cp >> 12));
            text[k++] = (char)(0x80 | ((cp >> 6) & 0x3Fu));
            text[k++] = (char)(0x80 | (cp & 0x3Fu));
        } else {
            text[k++] = (char)(0xF0 | (cp >> 18));
            text[k++] = (char)(0x80 | ((cp >> 12) & 0x3Fu));
            text[k++] = (char)(0x80 | ((cp >> 6) & 0x3Fu));
            text[k++] = (char)(0x80 | (cp & 0x3Fu));
        }
    }
    WangStr *out = wang_str_new(text, k);
    if (!out) ptr_error("ptr.read_wide: out of memory");
    return out;
}

/* Cache keys must outlive the caller: Ptr.Resolve may pass a temporary
 * string, unlike the static DLL names used in generated extern thunks. */
typedef struct PtrLibrary {
    struct PtrLibrary *next;
    void *handle;
    char name[1];
} PtrLibrary;
static PtrLibrary *ptr_libraries;

static void *ptr_find_library(const char *name) {
    for (PtrLibrary *lib = ptr_libraries; lib; lib = lib->next) {
        PtrSize n = 0;
        while (name[n] && name[n] == lib->name[n]) ++n;
        if (name[n] == lib->name[n]) return lib->handle;
    }
    return 0;
}

void *wang_ffi_resolve(const char *dll, const char *fn) {
    ptr_enter();
    void *h = ptr_find_library(dll);
    ptr_leave();
    if (!h) {
        /* Never hold the pointer lock while running platform loader hooks. */
#if defined(WANG_FREESTANDING) || defined(_WIN32)
        void *loaded = LoadLibraryA(dll);
#else
        void *loaded = dlopen(dll, RTLD_NOW | RTLD_LOCAL);
#endif
        if (!loaded) {
#if defined(WANG_FREESTANDING) || defined(_WIN32)
            unsigned long code = GetLastError();
#else
            const char *detail = dlerror();
#endif
            ptr_err_text("wang: ffi: cannot open library \"");
            ptr_err_text(dll);
            ptr_err_text("\": ");
#if defined(WANG_FREESTANDING)
            char number[32];
            PtrSize pos = 0;
            fs_format_u64(number, &pos, sizeof(number)-1, code);
            number[pos] = 0;
            ptr_err_text("os error ");
            ptr_err_text(number);
#elif defined(_WIN32)
            fprintf(stderr, "os error %lu", code);
#else
            ptr_err_text(detail ? detail : "unknown loader error");
#endif
            ptr_err_text(" (symbol: ");
            ptr_err_text(fn);
            ptr_err_text(")\n");
            ptr_exit();
        }
        PtrSize len = ptr_strlen(dll);
        if (len > ~(PtrSize)0 - sizeof(PtrLibrary)) ptr_error("ptr.resolve: name too long");
        PtrLibrary *entry = (PtrLibrary *)ptr_zero(sizeof(PtrLibrary) + len);
        if (!entry) ptr_error("ptr.resolve: out of memory");
        ptr_copy(entry->name, dll, len + 1);
        entry->handle = loaded;
        ptr_enter();
        h = ptr_find_library(dll);
        if (!h) {
            entry->next = ptr_libraries;
            ptr_libraries = entry;
            h = loaded;
            entry = 0;
        }
        ptr_leave();
        if (entry) {
            ptr_release(entry);
#if defined(WANG_FREESTANDING) || defined(_WIN32)
            FreeLibrary(loaded);
#else
            dlclose(loaded);
#endif
        }
    }
#if defined(WANG_FREESTANDING) || defined(_WIN32)
    void *p = (void *)GetProcAddress(h, fn);
#else
    void *p = dlsym(h, fn);
#endif
    if (!p) {
        ptr_err_text("wang: ffi: cannot resolve `");
        ptr_err_text(fn);
        ptr_err_text("` in library \"");
        ptr_err_text(dll);
        ptr_err_text("\"\n");
        ptr_exit();
    }
    return p;
}

static char *ptr_export_name(const WangStr *s) {
    if (!s || !s->data || !s->len) ptr_error("ptr.resolve: empty library or symbol");
    if (s->len >= (~(PtrSize)0 >> 1)) ptr_error("ptr.resolve: name too long");
    char *name = (char *)ptr_zero(s->len + 1);
    if (!name) ptr_error("ptr.resolve: out of memory");
    for (PtrSize i = 0; i < s->len; ++i) {
        if (!s->data[i]) ptr_error("ptr.resolve: embedded NUL in library or symbol");
        name[i] = s->data[i];
    }
    return name;
}

void *wang_ptr_resolve(const WangStr *dll, const WangStr *fn) {
    char *name = ptr_export_name(dll);
    char *symbol = ptr_export_name(fn);
    void *p = wang_ffi_resolve(name, symbol);
    ptr_release(symbol);
    ptr_release(name);
    return p;
}
#undef ptr_copy
#undef ptr_strlen

/* ---------------------------------------------------------------------
 * float -> string. This mirrors the interpreter's `format_float`
 * (crates/wang-core/src/value.rs) byte for byte, because AOT output must
 * match the interpreter verbatim:
 *
 *   NaN                -> "NaN"
 *   +/-Inf             -> "Inf" / "-Inf"
 *   integral, |v|<1e16 -> one fractional digit ("1.0", "-0.0")
 *   otherwise          -> shortest decimal that round-trips to the same
 *                         double, never exponential notation
 *
 * The freestanding lane has no CRT, so no snprintf("%g"): the exact decimal
 * expansion is built with a small big-integer and the shortest round-tripping
 * digit string is searched directly.
 * --------------------------------------------------------------------- */

#define RT_DEC_CAP 1024 /* max exact decimal digits of a finite double: 768 */
#define RT_BIG_LIMBS 96 /* 96*32 = 3072 bits > 5^1076 * 2^55 */

typedef struct {
    int n;
    unsigned int w[RT_BIG_LIMBS];
} rt_big;

static void rt_big_clear(rt_big *b) {
    int i;
    for (i = 0; i < RT_BIG_LIMBS; ++i) {
        b->w[i] = 0;
    }
    b->n = 0;
}

static void rt_big_set(rt_big *b, unsigned long long v) {
    rt_big_clear(b);
    b->w[0] = (unsigned int)(v & 0xFFFFFFFFu);
    b->w[1] = (unsigned int)(v >> 32);
    b->n = b->w[1] != 0 ? 2 : (b->w[0] != 0 ? 1 : 0);
}

static void rt_big_mul5(rt_big *b) {
    unsigned long long c = 0;
    int i;
    for (i = 0; i < b->n; ++i) {
        unsigned long long t = (unsigned long long)b->w[i] * 5u + c;
        b->w[i] = (unsigned int)(t & 0xFFFFFFFFu);
        c = t >> 32;
    }
    if (c != 0 && b->n < RT_BIG_LIMBS) {
        b->w[b->n++] = (unsigned int)c;
    }
}

static void rt_big_shl(rt_big *b, int bits) {
    int words, rem, i;
    if (bits <= 0 || b->n == 0) {
        return;
    }
    words = bits / 32;
    rem = bits % 32;
    if (words != 0) {
        if (b->n + words > RT_BIG_LIMBS) {
            return;
        }
        for (i = b->n - 1; i >= 0; --i) {
            b->w[i + words] = b->w[i];
        }
        for (i = 0; i < words; ++i) {
            b->w[i] = 0;
        }
        b->n += words;
    }
    if (rem != 0) {
        unsigned long long c = 0;
        for (i = 0; i < b->n; ++i) {
            unsigned long long t = ((unsigned long long)b->w[i] << rem) | c;
            b->w[i] = (unsigned int)(t & 0xFFFFFFFFu);
            c = t >> 32;
        }
        if (c != 0 && b->n < RT_BIG_LIMBS) {
            b->w[b->n++] = (unsigned int)c;
        }
    }
}

/* Base-10^9 long division; returns the digit count written to out[]. */
static int rt_big_dec(const rt_big *b, char *out) {
    rt_big t = *b;
    int len = 0;
    int i;
    if (t.n == 0) {
        out[0] = '0';
        return 1;
    }
    while (t.n > 0) {
        unsigned long long r = 0;
        for (i = t.n - 1; i >= 0; --i) {
            unsigned long long cur = (r << 32) | (unsigned long long)t.w[i];
            t.w[i] = (unsigned int)(cur / 1000000000u);
            r = cur % 1000000000u;
        }
        for (i = 0; i < 9; ++i) {
            out[len++] = (char)('0' + (int)(r % 10));
            r /= 10;
        }
        while (t.n > 0 && t.w[t.n - 1] == 0) {
            --t.n;
        }
    }
    /* digits came out least-significant-first; flip and drop leading zeros */
    for (i = 0; i < len / 2; ++i) {
        char c = out[i];
        out[i] = out[len - 1 - i];
        out[len - 1 - i] = c;
    }
    i = 0;
    while (i < len - 1 && out[i] == '0') {
        ++i;
    }
    if (i != 0) {
        int k;
        for (k = 0; k < len - i; ++k) {
            out[k] = out[k + i];
        }
        len -= i;
    }
    return len;
}

/* Exact decimal of `mant * 2^e` (mant > 0) as value = 0.<digits> * 10^exp,
 * with no trailing zeros in digits. */
static void rt_exact(unsigned long long mant, int e, char *digits, int *dlen, int *exp) {
    rt_big b;
    char raw[RT_DEC_CAP];
    int len, i;
    rt_big_set(&b, mant);
    if (e < 0) {
        for (i = 0; i < -e; ++i) {
            rt_big_mul5(&b);
        }
    } else if (e > 0) {
        rt_big_shl(&b, e);
    }
    len = rt_big_dec(&b, raw);
    i = len;
    while (i > 1 && raw[i - 1] == '0') {
        --i;
    }
    *exp = len + (e < 0 ? e : 0);
    *dlen = i;
    for (len = 0; len < i; ++len) {
        digits[len] = raw[len];
    }
}

/* Round exact digits to p significant digits (half-even), writing exactly
 * p digits. The decimal point position only moves when the rounding carries
 * all the way out (999...9 -> 10^p). */
static void rt_round_p(const char *vd, int vn, int ve, int p, char *out, int *exp) {
    int i;
    int up;
    if (vn <= p) {
        for (i = 0; i < vn; ++i) {
            out[i] = vd[i];
        }
        for (; i < p; ++i) {
            out[i] = '0';
        }
        *exp = ve;
        return;
    }
    if (vd[p] > '5') {
        up = 1;
    } else if (vd[p] < '5') {
        up = 0;
    } else {
        int any = 0;
        for (i = p + 1; i < vn; ++i) {
            if (vd[i] != '0') {
                any = 1;
                break;
            }
        }
        if (any) {
            up = 1;
        } else {
            up = ((vd[p - 1] - '0') & 1) != 0;
        }
    }
    for (i = 0; i < p; ++i) {
        out[i] = vd[i];
    }
    *exp = ve;
    if (!up) {
        return;
    }
    for (i = p - 1; i >= 0; --i) {
        if (out[i] == '9') {
            out[i] = '0';
        } else {
            out[i] = (char)(out[i] + 1);
            return;
        }
    }
    out[0] = '1';
    for (i = 1; i < p; ++i) {
        out[i] = '0';
    }
    *exp = ve + 1;
}

/* Compare two values written as 0.<digits> * 10^exp. */
static int rt_dec_cmp(const char *a, int alen, int aexp, const char *b, int blen, int bexp) {
    int n, i;
    if (aexp != bexp) {
        return aexp < bexp ? -1 : 1;
    }
    n = alen > blen ? alen : blen;
    for (i = 0; i < n; ++i) {
        char ca = i < alen ? a[i] : '0';
        char cb = i < blen ? b[i] : '0';
        if (ca != cb) {
            return ca < cb ? -1 : 1;
        }
    }
    return 0;
}

/* Shortest round-tripping decimal for a finite, non-integral fast-path
 * double. Writes into out and returns the length. */
/* format_float() from crates/wang-core/src/value.rs, in three cases. */
static int rt_fmt_decimal(double value, char *out, int cap);

static int rt_fmt_float(double value, char *buf, int cap) {
    union {
        double f;
        unsigned long long u;
    } cv;
    unsigned long long raw;
    int neg, i, len;

    cv.f = value;
    raw = cv.u;
    neg = (int)(raw >> 63);
    if ((raw & 0x7FF0000000000000ULL) == 0x7FF0000000000000ULL) {
        const char *text;
        if ((raw & 0xFFFFFFFFFFFFFULL) != 0) {
            text = "NaN";
        } else {
            text = neg ? "-Inf" : "Inf";
        }
        len = 0;
        while (text[len] != '\0' && len + 1 < cap) {
            buf[len] = text[len];
            ++len;
        }
        buf[len] = '\0';
        return len;
    }
    /* Integral magnitudes below 1e16 always keep one fractional digit. */
    if (value > -1e16 && value < 1e16) {
        char itmp[24];
        int n = 0;
        unsigned long long mag;
        cv.u = raw & 0x7FFFFFFFFFFFFFFFULL;
        if (cv.f == (double)(long long)cv.f) {
            mag = (unsigned long long)cv.f;
            if (mag == 0) {
                itmp[n++] = '0';
            }
            while (mag > 0) {
                itmp[n++] = (char)('0' + (int)(mag % 10));
                mag /= 10;
            }
            len = 0;
            if (neg && len + 1 < cap) {
                buf[len++] = '-';
            }
            for (i = n - 1; i >= 0 && len + 1 < cap; --i) {
                buf[len++] = itmp[i];
            }
            if (len + 2 < cap) {
                buf[len++] = '.';
                buf[len++] = '0';
            }
            buf[len] = '\0';
            return len;
        }
    }
    return rt_fmt_decimal(value, buf, cap);
}

static int rt_fmt_decimal(double value, char *out, int cap) {
    union {
        double f;
        unsigned long long u;
    } cv;
    char vd[RT_DEC_CAP];
    char lod[RT_DEC_CAP];
    char hid[RT_DEC_CAP];
    char trial[24];
    char best[24];
    int vn, ve, lon, loe, hin, hie;
    int p, k, i;
    int neg;
    unsigned long long m, lo_mant, hi_mant;
    int e, lo_e, hi_e, m_even, bestdexp;
    unsigned long long raw;

    cv.f = value;
    raw = cv.u;
    neg = (int)(raw >> 63);
    p = (int)((raw >> 52) & 0x7FF);
    m = raw & 0xFFFFFFFFFFFFFULL;
    if (p == 0) {
        e = -1074; /* subnormal */
    } else {
        m |= (unsigned long long)1 << 52;
        e = p - 1075;
    }

    rt_exact(m, e, vd, &vn, &ve);

    /* Rounding interval around |v|: a candidate round-trips exactly when it
     * lands in (v - h_lo, v + h_hi). Landing on a bound is an IEEE tie, which
     * keeps the even mantissa. */
    if (m == ((unsigned long long)1 << 52) && e >= -1073) {
        lo_mant = 4 * m - 1;
        lo_e = e - 2;
    } else {
        lo_mant = 2 * m - 1;
        lo_e = e - 1;
    }
    hi_mant = 2 * m + 1;
    hi_e = e - 1;
    m_even = (m & 1) == 0;
    rt_exact(lo_mant, lo_e, lod, &lon, &loe);
    rt_exact(hi_mant, hi_e, hid, &hin, &hie);

    for (p = 1; p <= 17; ++p) {
        int cexp = 0;
        int found = 0;
        rt_round_p(vd, vn, ve, p, trial, &cexp);
        /* M0 is the p-digit value nearest |v|; when it misses the interval,
         * walk outward - at most three grid points fit, so five steps cover
         * every case. */
        for (k = 0; k < 5 && !found; ++k) {
            int off = k == 0 ? 0 : ((k & 1) ? (k + 1) / 2 : -(k / 2));
            int dexp = cexp;
            int usable = 1;
            int c;
            for (i = 0; i < p; ++i) {
                best[i] = trial[i];
            }
            if (off > 0) {
                for (i = p - 1; i >= 0; --i) {
                    if (best[i] == '9') {
                        best[i] = '0';
                    } else {
                        best[i] = (char)(best[i] + 1);
                        break;
                    }
                }
                if (i < 0) {
                    best[0] = '1';
                    for (i = 1; i < p; ++i) {
                        best[i] = '0';
                    }
                    dexp = cexp + 1;
                }
            } else if (off < 0) {
                for (i = p - 1; i >= 0; --i) {
                    if (best[i] == '0') {
                        best[i] = '9';
                    } else {
                        best[i] = (char)(best[i] - 1);
                        break;
                    }
                }
                if (i < 0) {
                    usable = 0;
                }
            }
            if (!usable) {
                continue;
            }
            c = rt_dec_cmp(best, p, dexp, lod, lon, loe);
            if (c < 0 || (c == 0 && !m_even)) {
                continue;
            }
            c = rt_dec_cmp(best, p, dexp, hid, hin, hie);
            if (c > 0 || (c == 0 && !m_even)) {
                continue;
            }
            bestdexp = dexp;
            found = 1;
        }
        if (found) {
            int len = 0;
            int n = p;
            while (n > 1 && best[n - 1] == '0') {
                --n;
            }
            if (neg) {
                out[len++] = '-';
            }
            if (bestdexp <= 0) {
                if (len + 3 >= cap) {
                    break;
                }
                out[len++] = '0';
                out[len++] = '.';
                for (i = 0; i < -bestdexp && len + 1 < cap; ++i) {
                    out[len++] = '0';
                }
                for (i = 0; i < n && len + 1 < cap; ++i) {
                    out[len++] = best[i];
                }
            } else if (bestdexp >= n) {
                for (i = 0; i < n && len + 1 < cap; ++i) {
                    out[len++] = best[i];
                }
                for (i = 0; i < bestdexp - n && len + 1 < cap; ++i) {
                    out[len++] = '0';
                }
            } else {
                for (i = 0; i < bestdexp && len + 1 < cap; ++i) {
                    out[len++] = best[i];
                }
                if (len + 1 < cap) {
                    out[len++] = '.';
                }
                for (; i < n && len + 1 < cap; ++i) {
                    out[len++] = best[i];
                }
            }
            if (len < cap) {
                out[len] = '\0';
                return len;
            }
            break;
        }
    }
    /* Unreachable for finite doubles (17 digits always round-trips), but
     * never hand back an empty string. */
    out[0] = '0';
    out[1] = '\0';
    return 1;
}


#if defined(WANG_FREESTANDING)
/* ---- freestanding implementation (hello-scale subset) ------------------ */

static WangStr *fs_str_alloc_cap(fs_size_t len, fs_size_t cap) {
    WangStr *s = (WangStr *)fs_alloc_raw(sizeof(WangStr), 0);
    if (s == 0) {
        return 0;
    }
    s->data = (char *)fs_alloc_raw(cap + 1u, 1);
    if (s->data == 0) {
        return 0;
    }
    s->len = len;
    s->cap = cap;
    s->data[len] = '\0';
    return s;
}

static WangStr *fs_str_alloc(fs_size_t len) {
    return fs_str_alloc_cap(len, len);
}

WangStr *wang_str_new(const char *ptr, fs_size_t len) {
    WangStr *s = fs_str_alloc(len);
    if (s == 0) {
        return 0;
    }
    if (len != 0 && ptr != 0) {
        wang_memcpy(s->data, ptr, len);
    }
    return s;
}

static fs_size_t fs_capacity_for(fs_size_t need) {
    if (need < 8u) {
        return 8u;
    }
    fs_size_t p = 8u;
    while (p < need) {
        p *= 2u;
    }
    return p;
}

/* String concatenation.
 *
 * Lifecycle contract relied on here: the AOT lowering passes the previous
 * binding as `a`; once this call returns that local is overwritten and `a`
 * is never referenced again. No other value aliases it in the scalar/string
 * lowering (eq/cmp are const readers and retain nothing). When the left
 * buffer has spare capacity we append in place; otherwise we allocate a
 * fresh doubling-capacity string and release the previous left operand back
 * to the free-list. Bytes are copied out of `a` before either free, so a
 * self-alias (`a == b`) cannot read freed memory. */
WangStr *wang_str_concat(const WangStr *a, const WangStr *b) {
    fs_size_t alen = a == 0 ? 0 : a->len;
    fs_size_t blen = b == 0 ? 0 : b->len;
    fs_size_t need = alen + blen;
    if (a != 0) {
        WangStr *ma = (WangStr *)a;
        if (ma->cap >= need) {
            if (blen != 0) {
                wang_memcpy(ma->data + alen, b->data, blen);
            }
            ma->len = need;
            ma->data[need] = '\0';
            return ma;
        }
        WangStr *s = fs_str_alloc_cap(need, fs_capacity_for(need));
        if (s == 0) {
            return 0;
        }
        if (alen != 0) {
            wang_memcpy(s->data, a->data, alen);
        }
        if (blen != 0) {
            wang_memcpy(s->data + alen, b->data, blen);
        }
        fs_free(a->data);
        fs_free((void *)a);
        return s;
    }
    WangStr *s = fs_str_alloc_cap(need, fs_capacity_for(need));
    if (s == 0) {
        return 0;
    }
    if (blen != 0) {
        wang_memcpy(s->data, b->data, blen);
    }
    return s;
}

WangStr *wang_str_from_int(fs_i64 value) {
    char buf[32];
    fs_u64 v;
    fs_size_t i = sizeof(buf);
    fs_bool neg = value < 0;
    // Negate in unsigned space. `v = -v` is undefined for i64::MIN and MSVC
    // leaves v negative, so the digit loop never ran and -9223372036854775808
    // formatted as a bare "-". The cast to i64 of -inf produces exactly that
    // value, so the bug was reachable from ordinary Wang source.
    if (neg) {
        v = 0u - (fs_u64)value;
    } else {
        v = (fs_u64)value;
    }
    buf[--i] = '\0';
    if (v == 0) {
        buf[--i] = '0';
    }
    while (v > 0 && i > 0) {
        buf[--i] = (char)('0' + (unsigned)(v % 10));
        v /= 10;
    }
    if (neg && i > 0) {
        buf[--i] = '-';
    }
    return wang_str_new(buf + i, wang_strlen(buf + i));
}

WangStr *wang_str_from_float(double value) {
    char buf[512];
    int n = rt_fmt_float(value, buf, (int)sizeof(buf));
    return wang_str_new(buf, (fs_size_t)n);
}

WangStr *wang_str_from_bool(fs_i64 value) {
    return value != 0 ? wang_str_new("true", 4) : wang_str_new("false", 5);
}

fs_i64 wang_str_eq(const WangStr *a, const WangStr *b) {
    fs_size_t alen = a == 0 ? 0 : a->len;
    fs_size_t blen = b == 0 ? 0 : b->len;
    if (alen != blen) {
        return 0;
    }
    if (alen == 0) {
        return 1;
    }
    for (fs_size_t i = 0; i < alen; ++i) {
        if (a->data[i] != b->data[i]) {
            return 0;
        }
    }
    return 1;
}

fs_i64 wang_str_cmp(const WangStr *a, const WangStr *b) {
    fs_size_t alen = a == 0 ? 0 : a->len;
    fs_size_t blen = b == 0 ? 0 : b->len;
    fs_size_t common = alen < blen ? alen : blen;
    for (fs_size_t i = 0; i < common; ++i) {
        /* Match memcmp and the VM for UTF-8 bytes above 0x7f. */
        unsigned char lhs = (unsigned char)a->data[i];
        unsigned char rhs = (unsigned char)b->data[i];
        if (lhs < rhs) {
            return -1;
        }
        if (lhs > rhs) {
            return 1;
        }
    }
    if (alen == blen) {
        return 0;
    }
    return alen < blen ? -1 : 1;
}

void wang_print_str(const WangStr *s) {
    if (s != 0 && s->len != 0) {
        fs_write(s->data, s->len);
    }
}

void wang_println_str(const WangStr *s) {
    fs_heap_enter();
    wang_print_str(s);
    fs_write("\n", 1);
    fs_heap_leave();
}

void wang_print_int(fs_i64 value) {
    WangStr *s = wang_str_from_int(value);
    wang_print_str(s);
}

void wang_println_int(fs_i64 value) {
    WangStr *s = wang_str_from_int(value);
    wang_println_str(s);
}

void wang_print_float(double value) {
    char buf[512];
    int n = rt_fmt_float(value, buf, (int)sizeof(buf));
    if (n > 0) {
        fs_write(buf, (fs_size_t)n);
    }
}

void wang_println_float(double value) {
    char buf[512];
    int n = rt_fmt_float(value, buf, (int)sizeof(buf));
    if (n > 0) {
        fs_write(buf, (fs_size_t)n);
    }
    fs_write("\n", 1);
}

void wang_print_bool(fs_i64 value) {
    fs_write(value != 0 ? "true" : "false", value != 0 ? 4 : 5);
}

void wang_println_bool(fs_i64 value) {
    fs_write(value != 0 ? "true\n" : "false\n", value != 0 ? 5 : 6);
}

/* Unused in the hello subset: defined as stubs so every declared symbol
 * resolves. Channels/tasks/tokens are not functional under freestanding v1. */
/* Bounded channels. The hosted runtime uses a condvar; freestanding keeps the
 * same semantics with a per-channel critical section plus 1 ms polling, which
 * needs no CRT and matches the interpreter for send/receive/close ordering. */
void wang_fail(const char *ptr, fs_size_t len);
static int fs_task_should_stop(void);
static int fs_task_can_select_pair(void);
extern void InitializeCriticalSection(fs_ptr cs);
extern void EnterCriticalSection(fs_ptr cs);
extern void LeaveCriticalSection(fs_ptr cs);

typedef struct FsChan {
    fs_i64 cap;
    fs_i64 len;
    fs_i64 head;
    volatile fs_i64 closed;
    volatile fs_i64 private_handoff; /* one checked producer and consumer */
    fs_i64 self_parent; /* private one-shot sender identity (self or selected observer) */
    fs_i64 *data;
    fs_i64 cs[8]; /* opaque RTL_CRITICAL_SECTION (40 bytes, 8-aligned) */
} FsChan;

static FsChan *fs_chan(fs_i64 h) { return (FsChan *)(fs_size_t)h; }

/* Bounded ordinary pair observation. The generation gate is never held
 * while taking a channel or task (heap) gate. Mutation publishes its pulse
 * after unlocking the channel, and before a parked waiter can miss it. */
extern void AcquireSRWLockExclusive(fs_ptr lock);
extern void ReleaseSRWLockExclusive(fs_ptr lock);
extern fs_bool SleepConditionVariableSRW(fs_ptr cv, fs_ptr lock, fs_dword ms, fs_dword flags);
extern void WakeAllConditionVariable(fs_ptr cv);
static fs_ptr fs_channel_select_lock; /* SRWLOCK_INIT == zero */
static fs_ptr fs_channel_select_cv;   /* CONDITION_VARIABLE_INIT == zero */
static fs_u64 fs_channel_select_version;

static void fs_channel_notify_selectors(void) {
    AcquireSRWLockExclusive(&fs_channel_select_lock);
    ++fs_channel_select_version;
    WakeAllConditionVariable(&fs_channel_select_cv);
    ReleaseSRWLockExclusive(&fs_channel_select_lock);
}

static fs_u64 fs_channel_selection_version(void) {
    AcquireSRWLockExclusive(&fs_channel_select_lock);
    fs_u64 result = fs_channel_select_version;
    ReleaseSRWLockExclusive(&fs_channel_select_lock);
    return result;
}

static int fs_channel_wait_after(fs_u64 observed) {
    AcquireSRWLockExclusive(&fs_channel_select_lock);
    int ok = 1;
    while (fs_channel_select_version == observed) {
        if (!SleepConditionVariableSRW(&fs_channel_select_cv, &fs_channel_select_lock, 0xffffffffu, 0)) {
            ok = 0;
            break;
        }
    }
    ReleaseSRWLockExclusive(&fs_channel_select_lock);
    return ok;
}

fs_i64 wang_channel_select_pair(fs_i64 a, fs_i64 b) {
    FsChan *left = fs_chan(a), *right = fs_chan(b);
    if (left == 0 || right == 0) return -3; /* invalid input, not an index */
    if (!fs_task_can_select_pair()) return -1; /* explicit scope refusal */
    if (fs_task_should_stop()) return -2; /* generated cleanup, not an index */
    FsChan *first = (fs_size_t)left <= (fs_size_t)right ? left : right;
    FsChan *second = first == left ? right : left;
    for (;;) {
        fs_u64 observed = fs_channel_selection_version();
        if (fs_task_should_stop()) return -2;
        EnterCriticalSection(first->cs);
        if (second != first) EnterCriticalSection(second->cs);
        int l = left->len != 0 || left->closed;
        int r = right->len != 0 || right->closed;
        if (second != first) LeaveCriticalSection(second->cs);
        LeaveCriticalSection(first->cs);
        if (fs_task_should_stop()) return -2;
        if (l) return 0;
        if (r) return 1;
        if (!fs_channel_wait_after(observed)) return -3;
    }
}

fs_i64 wang_channel_create(fs_i64 c) {
    if (c < 1) {
        c = 1;
    }
    if (c > 1000000) {
        c = 1000000;
    }
    FsChan *ch = (FsChan *)wang_rt_alloc(sizeof(FsChan));
    if (ch == 0) {
        return 0;
    }
    ch->cap = c;
    ch->len = 0;
    ch->head = 0;
    ch->closed = 0;
    ch->private_handoff = 0;
    ch->self_parent = 0;
    ch->data = (fs_i64 *)wang_rt_alloc((fs_size_t)c * sizeof(fs_i64));
    if (ch->data == 0) {
        wang_rt_free(ch);
        return 0;
    }
    InitializeCriticalSection((fs_ptr)ch->cs);
    return (fs_i64)(fs_size_t)ch;
}

static fs_i64 fs_channel_offer(FsChan *ch, fs_i64 v) {
    fs_i64 ok = 0;
    EnterCriticalSection((fs_ptr)ch->cs);
    if (!ch->closed && ch->len < ch->cap) {
        ch->data[(ch->head + ch->len) % ch->cap] = v;
        ch->len += 1;
        ok = 1;
    }
    LeaveCriticalSection((fs_ptr)ch->cs);
    if (ok) fs_channel_notify_selectors();
    return ok;
}

enum { FS_PRIVATE_OBSERVER = 1, FS_PRIVATE_ANNOUNCEMENT = 2, FS_PRIVATE_SELF = 3,
       FS_PRIVATE_SEED, FS_PENDING_ACK, FS_MISSING_MARKER, FS_AWAIT_MARKER };
static int fs_select_take(FsChan *ch, fs_i64 value);
static fs_i64 fs_select_ack(FsChan *ch, fs_i64 value);
static fs_i64 fs_select_marker(FsChan *ch, fs_i64 value);
static fs_i64 fs_self_offer(FsChan *ch, fs_i64 value);
static int fs_self_accept(FsChan *ch, fs_i64 value);
static fs_i64 fs_scope_publish(FsChan *ch, fs_i64 child);
static fs_i64 fs_drain_announce(FsChan *ch, fs_i64 value);

fs_i64 wang_channel_try_send(fs_i64 h, fs_i64 v) {
    FsChan *ch = fs_chan(h);
    if (ch && ch->private_handoff == FS_PRIVATE_ANNOUNCEMENT) return fs_drain_announce(ch, v);
    if (ch && ch->private_handoff == FS_AWAIT_MARKER) return fs_select_marker(ch, v);
    return ch && !ch->private_handoff ? fs_channel_offer(ch, v) : 0;
}

fs_i64 wang_channel_send(fs_i64 h, fs_i64 v) {
    FsChan *ch = fs_chan(h);
    if (ch == 0) {
        return 0;
    }
    if (ch->private_handoff == FS_PRIVATE_OBSERVER) return fs_scope_publish(ch, v);
    if (ch->private_handoff == FS_PRIVATE_SELF) return fs_self_offer(ch, v);
    if (ch->private_handoff == FS_PENDING_ACK || ch->private_handoff == FS_MISSING_MARKER)
        return fs_select_ack(ch, v);
    if (ch->private_handoff) return 0;
    for (;;) {
        if (fs_channel_offer(ch, v)) {
            return 1;
        }
        EnterCriticalSection((fs_ptr)ch->cs);
        fs_i64 closed = ch->closed;
        LeaveCriticalSection((fs_ptr)ch->cs);
        if (closed) {
            const char *msg = "send on closed channel";
            wang_fail(msg, 24);
            return 0;
        }
        if (fs_task_should_stop()) {
            return 0;
        }
        Sleep(1);
    }
}

fs_i64 wang_channel_try_receive(fs_i64 h) {
    FsChan *ch = fs_chan(h);
    if (ch == 0 || ch->private_handoff == FS_PRIVATE_SELF || ch->private_handoff == FS_PRIVATE_SEED) {
        return 0;
    }
    fs_i64 value = 0;
    EnterCriticalSection((fs_ptr)ch->cs);
    if (ch->len > 0) {
        value = ch->data[ch->head];
        ch->head = (ch->head + 1) % ch->cap;
        ch->len -= 1;
    }
    LeaveCriticalSection((fs_ptr)ch->cs);
    return value;
}

fs_i64 wang_channel_receive(fs_i64 h) {
    FsChan *ch = fs_chan(h);
    if (ch == 0) {
        return 0;
    }
    for (;;) {
        EnterCriticalSection((fs_ptr)ch->cs);
        if (ch->len > 0) {
            fs_i64 value = ch->data[ch->head];
            if ((ch->private_handoff == FS_PRIVATE_SELF && !fs_self_accept(ch, value)) ||
                (ch->private_handoff == FS_PRIVATE_SEED && !fs_select_take(ch, value))) {
                LeaveCriticalSection((fs_ptr)ch->cs);
                return 0;
            }
            ch->head = (ch->head + 1) % ch->cap;
            ch->len -= 1;
            LeaveCriticalSection((fs_ptr)ch->cs);
            return value;
        }
        fs_i64 closed = ch->closed;
        LeaveCriticalSection((fs_ptr)ch->cs);
        if (closed) {
            return 0;
        }
        if (fs_task_should_stop()) {
            return 0;
        }
        Sleep(1);
    }
}

fs_i64 wang_channel_receive_or(fs_i64 h, fs_i64 fb) {
    FsChan *ch = fs_chan(h);
    if (ch == 0) {
        return fb;
    }
    fs_i64 got = 0;
    EnterCriticalSection((fs_ptr)ch->cs);
    fs_i64 has = ch->len > 0 && ch->private_handoff != FS_PRIVATE_SEED;
    if (has) {
        got = ch->data[ch->head];
        ch->head = (ch->head + 1) % ch->cap;
        ch->len -= 1;
    }
    LeaveCriticalSection((fs_ptr)ch->cs);
    return has ? got : fb;
}

fs_i64 wang_channel_close(fs_i64 h) {
    FsChan *ch = fs_chan(h);
    if (ch == 0) {
        return 0;
    }
    EnterCriticalSection((fs_ptr)ch->cs);
    ch->closed = 1;
    LeaveCriticalSection((fs_ptr)ch->cs);
    fs_channel_notify_selectors();
    return 1;
}

fs_i64 wang_channel_closed(fs_i64 h) {
    FsChan *ch = fs_chan(h);
    if (ch == 0) {
        return 0;
    }
    EnterCriticalSection((fs_ptr)ch->cs);
    fs_i64 closed = ch->closed;
    LeaveCriticalSection((fs_ptr)ch->cs);
    return closed;
}

fs_i64 wang_channel_len(fs_i64 h) {
    FsChan *ch = fs_chan(h);
    if (ch == 0) {
        return 0;
    }
    EnterCriticalSection((fs_ptr)ch->cs);
    fs_i64 len = ch->len;
    LeaveCriticalSection((fs_ptr)ch->cs);
    return len;
}

fs_i64 wang_channel_capacity(fs_i64 h) {
    FsChan *ch = fs_chan(h);
    return ch == 0 ? 0 : ch->cap;
}
/* Threaded tasks. These used to be no-op stubs so `wang func f(...)` silently
 * dropped the worker body: the freestanding object is what the in-tree linker
 * consumes, so the hosted implementation below never ran in native builds.
 * CreateThread needs no CRT, and the per-task record lives on the shared
 * free-list arena (`wang_rt_alloc`), so nothing here pulls in libc. */
extern fs_handle CreateThread(fs_ptr sa, fs_size_t stack, fs_ptr start, fs_ptr param, fs_dword flags, fs_dword *tid);

extern fs_bool CloseHandle(fs_handle h);

typedef void (*fs_task_entry)(fs_ptr);
typedef fs_i64 (*fs_resume_entry)(fs_ptr, fs_i64, fs_i64);

typedef struct FsTaskRec FsTaskRec;
typedef struct FsResume FsResume;
/* Private to this scheduler. A dormant ticket carries no previous outcome.
 * START and a refused dependency are not target terminal states. */
typedef enum {
    FS_RESUME_WAITING,
    FS_RESUME_START,
    FS_RESUME_COMPLETED,
    FS_RESUME_CANCELLED,
    FS_RESUME_FAILED,
    FS_RESUME_CYCLE
} FsResumeDelivery;

struct FsResume {
    FsTaskRec *task;
    FsResume *next;
    FsResume **target_link;
    FsResume *next_dormant;
    FsResume **dormant_link;
    fs_resume_entry entry;
    fs_i64 slots[WANG_RESUME_FRAME_SLOTS]; /* captures, spills, initialized mask, next PC */
    fs_u64 targets;
    fs_u32 sites;
    fs_u64 edges;
    unsigned remaining;
    fs_i64 pc;
    FsResumeDelivery delivery;
    int admitted;
    FsTaskRec *observed_i32; /* one nonescaping observer, never in the Task registry */
    fs_i64 delegated_leaf; /* one Ready-site child; never stored in a user spill */
};

struct FsTaskRec {
    fs_i64 worker_id;
    fs_handle thread;
    fs_task_entry entry;
    fs_ptr ctx;
    fs_i32 done; /* protected by the heap lock */
    fs_i32 requested; /* protected by the heap lock */
    fs_i32 terminal_cancelled; /* protected by the heap lock */
    fs_i64 tok; /* cancellation token pointer, 0 when the task has none */
    fs_i32 detached;
    struct FsTaskRec *parent;
    fs_size_t children;
    fs_i32 body_finished;
    fs_i32 child_cancelled;
    fs_i32 fallible;
    fs_i32 body_failed;
    fs_i32 child_failed;
    fs_i32 terminal_failed;
    fs_i32 deadline_reason;
    fs_i32 i32_pins; /* zero on all ordinary tasks; otherwise scheduler + observer */
    fs_i32 i32_staged;
    fs_i32 i32_value;
    fs_i32 scope_phase; /* private parent only, owned by its worker */
    fs_u8 root_deadline; /* immutable at publication, even after parent unlink */
    fs_u8 unit_observed; /* one external timer admission, under the heap gate */
    FsResume *active_drain; /* TLS owner only, valid strictly inside PC1 Ready */
    FsResume *waiters;

    FsTaskRec *registry_next;
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    struct FsSerial *serial; /* private only; the common resume frame stays unmodified */
#endif
};

/* Blocking primitives return to generated cancellation checks. Never exit
 * the OS thread here: stack locals and thunk captures still need releasing. */
extern fs_dword TlsAlloc(void);
extern fs_bool TlsSetValue(fs_dword slot, fs_ptr value);
extern fs_ptr TlsGetValue(fs_dword slot);
static fs_dword fs_task_tls = 0xFFFFFFFFu;
static fs_i64 fs_pending_workers = 0; /* includes dormant resume tickets */
static fs_i64 fs_next_worker_id = 2;
static fs_i64 fs_live_resume = 0;
static FsResume *fs_dormant_resumes = 0;
static FsTaskRec *fs_task_registry = 0; /* handled tasks already live for the process */
#define WANG_MAX_RESUMABLE_TASKS 256

extern fs_handle CreateEventA(fs_ptr attributes, fs_bool manual, fs_bool signalled, const char *name);
extern fs_bool SetEvent(fs_handle handle);
extern fs_dword WaitForSingleObject(fs_handle handle, fs_dword ms);
extern fs_u64 GetTickCount64(void);
static fs_handle fs_deadline_signal;
static fs_handle fs_deadline_thread;

/* Only after the former service has left the heap gate permanently. Holding
 * that gate while joining prevents even transient overlap of generations. */
static void fs_deadline_join_stopped(void) {
    if (fs_deadline_signal == 0 && fs_deadline_thread != 0) {
        WaitForSingleObject(fs_deadline_thread, 0xffffffffu);
        CloseHandle(fs_deadline_thread);
        fs_deadline_thread = 0;
    }
}

#if defined(WANG_PRIVATE_LOCAL_IO_PROBE)
static fs_handle fs_local_io_port;
static fs_handle fs_local_io_thread;
static int fs_local_integrity_failure;
static void fs_local_io_cancel_pulse(void);
static void fs_local_close_handle(fs_handle);
static void fs_local_io_join_stopped(void) {
    if (fs_local_io_port == 0 && fs_local_io_thread != 0) {
        if (WaitForSingleObject(fs_local_io_thread, 0xffffffffu) == 0) {
            fs_local_close_handle(fs_local_io_thread);
            fs_local_io_thread = 0;
        } else {
            fs_local_integrity_failure = 1;
        }
    }
}
#endif

void wang_task_drain(void) {
    for (;;) {
        fs_heap_enter();
        fs_i64 remaining = fs_pending_workers;
        if (remaining == 0 && fs_deadline_signal == 0) fs_deadline_join_stopped();
        else if (fs_deadline_signal != 0) ++remaining;
#if defined(WANG_PRIVATE_LOCAL_IO_PROBE)
        if (remaining == 0 && fs_local_io_port == 0) fs_local_io_join_stopped();
        else if (fs_local_io_port != 0) ++remaining;
#endif
        fs_heap_leave();
        if (!remaining) return;
        Sleep(1);
    }
}

static FsTaskRec *fs_cur_task(void) {
    if (fs_task_tls == 0xFFFFFFFFu) {
        return 0;
    }
    return (FsTaskRec *)TlsGetValue(fs_task_tls);
}

fs_i64 wang_thread_id(void) {
    FsTaskRec *t = fs_cur_task();
    return t ? t->worker_id : 1;
}

/* The heap lock protects ancestor links through terminal publication. */
static int fs_task_cancel_requested(FsTaskRec *t) {
    for (; t != 0; t = t->parent) {
        if (t->requested || (t->tok != 0 && *(fs_i64 *)(fs_size_t)t->tok != 0)) return 1;
    }
    return 0;
}

/* Target terminal publication and the dormancy claim share this heap lock. */
static void fs_resume_park_locked(FsResume *frame, FsTaskRec *target) {
    frame->next = target->waiters;
    frame->target_link = &target->waiters;
    if (frame->next != 0) frame->next->target_link = &frame->next;
    target->waiters = frame;
    frame->next_dormant = fs_dormant_resumes;
    frame->dormant_link = &fs_dormant_resumes;
    if (frame->next_dormant != 0) frame->next_dormant->dormant_link = &frame->next_dormant;
    fs_dormant_resumes = frame;
}

static void fs_resume_unindex(FsResume *frame) {
    *frame->dormant_link = frame->next_dormant;
    if (frame->next_dormant != 0) frame->next_dormant->dormant_link = frame->dormant_link;
    frame->dormant_link = 0;
    frame->target_link = 0;
}

static FsResume *fs_resume_collect_cancelled(void) {
    if (fs_deadline_signal != 0) SetEvent(fs_deadline_signal);
    fs_channel_notify_selectors();
#if defined(WANG_PRIVATE_LOCAL_IO_PROBE)
    fs_local_io_cancel_pulse();
#endif
    FsResume *discard = 0;
    for (FsResume *frame = fs_dormant_resumes; frame != 0;) {
        FsResume *next = frame->next_dormant;
        if (fs_task_cancel_requested(frame->task)) {
            *frame->target_link = frame->next;
            if (frame->next != 0) frame->next->target_link = frame->target_link;
            fs_resume_unindex(frame);
            frame->next = discard;
            discard = frame;
        }
        frame = next;
    }
    return discard;
}

/* Called under the heap gate, after final child drain and failure precedence.
 * Both registration orders must copy the same frozen outcome into the ticket. */
static FsResumeDelivery fs_resume_terminal(const FsTaskRec *target) {
    if (target->terminal_failed) return FS_RESUME_FAILED;
    if (target->terminal_cancelled) return FS_RESUME_CANCELLED;
    return FS_RESUME_COMPLETED;
}

/* Only the private child has pins. Both releases hold the heap gate, so
 * the losing side can never race a recycled record. */
static void fs_release_i32(FsTaskRec *child) {
    if (--child->i32_pins == 0) {
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
        fs_free_unlocked(child->serial); /* leaf identity survives until the last pin */
#endif
        fs_free_unlocked(child);
    }
}

static int fs_unit_alternating(fs_u64 targets) {
    return targets == WANG_UNIT_PARITY || targets == WANG_UNIT_SCHEDULED;
}
static FsTaskRec *fs_resume_target(FsResume *frame);
static int fs_counted_epoch(FsResume *f);
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
static int fs_serial_claim_locked(FsResume *frame, FsTaskRec *target);
static void fs_serial_retire_locked(FsResume *frame, int failed, FsResume **ready);
#endif
static void fs_resume_claim(FsResume *frame, FsTaskRec *target) {
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    if (frame->task->serial && !fs_serial_claim_locked(frame, target)) return;
#endif
    /* Both already-terminal and newly-published deliveries must belong
     * to the same selected epoch. Never project a mismatched terminal. */
    if (fs_unit_alternating(frame->targets) &&
        (!fs_counted_epoch(frame) || fs_resume_target(frame) != target)) {
        frame->delivery = FS_RESUME_WAITING;
        return;
    }
    frame->delivery = fs_resume_terminal(target);
    if (frame->targets != WANG_RESUME_PRODUCED_I32
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
        && !frame->task->serial
#endif
    ) return;
    /* Copy only the frozen payload, not a live reference. Publication and
     * registration on a terminal target use this exact same operation. */
    if (frame->delivery == FS_RESUME_COMPLETED) {
        frame->slots[WANG_RESUME_I32_KIND] = FS_CHILD_READY;
        frame->slots[WANG_RESUME_I32_VALUE] = target->i32_value;
    } else {
        frame->slots[WANG_RESUME_I32_KIND] =
            frame->delivery == FS_RESUME_CANCELLED ? FS_CHILD_CANCELLED : FS_CHILD_FAILED;
        frame->slots[WANG_RESUME_I32_VALUE] = 0;
    }
}

static void fs_task_finish(FsTaskRec *t, FsResume **ready) {
    t->body_finished = 1;
    while (t->body_finished && t->children == 0) {
        t->terminal_failed = t->body_failed || t->child_failed;
        t->terminal_cancelled = !t->terminal_failed && (t->child_cancelled || fs_task_cancel_requested(t));
        if (t->i32_pins && !t->terminal_cancelled && !t->i32_staged) t->terminal_failed = 1;
        FsResume *waiter = t->waiters;
        t->waiters = 0;
        while (waiter != 0) {
            FsResume *next = waiter->next;
            fs_resume_unindex(waiter);
            fs_resume_claim(waiter, t);
            waiter->next = *ready;
            *ready = waiter;
            waiter = next;
        }
        t->done = 1;
        FsTaskRec *parent = t->parent;
        if (parent == 0) return;
        parent->children--;
        parent->child_cancelled |= t->terminal_cancelled;
        parent->child_failed |= t->terminal_failed;
        t->parent = 0;
        if (t->i32_pins) fs_release_i32(t); /* scheduler, after final descendant */
        t = parent;
    }
}

static int fs_task_can_select_pair(void) {
    FsTaskRec *task = fs_cur_task();
    return task == 0 || task->fallible;
}

/* The trampoline marks completion only after generated cleanup. */
static int fs_task_should_stop(void) {
    FsTaskRec *t = fs_cur_task();
    if (t == 0) {
        return 0;
    }
    fs_heap_enter();
    int stop = fs_task_cancel_requested(t);
    fs_heap_leave();
    return stop;
}

static fs_dword fs_task_tramp(fs_ptr raw);

/* Private Win64 descriptor. The first four capture offsets match the
 * ordinary thunk. Only the tagged allocator path reserves the suffix.
 * Roles are one-based capture positions packed into three bits each. */
typedef struct FsScopeContext {
    fs_i64 tag;
    fs_i64 args[4];
    fs_i64 roles;        /* target, transport, effects, optional retained Arc */
    fs_i64 token;        /* a real cancellation token only for LaunchWith */
    fs_i64 child;        /* published handle, never the ownership edge */
    fs_i64 release_only; /* TLS setup failed: only the thunk's drop arm */
    fs_i64 sibling_entry; /* private identity, never a Wang function value */
    fs_i64 seed;          /* already evaluated right Task, seeded select only */
    fs_i64 seeded_entry;  /* local generated observer, never a Wang function value */
} FsScopeContext;
#define FS_SCOPE_TAG (-1ll)
#define FS_SCOPE_TOKEN (1ll << 12)
#define FS_SCOPE_DRAIN (1ll << 13)
/* [started, target, announced]: first task, transport, second task. */
#define FS_DRAIN_ROLES (FS_SCOPE_DRAIN | 1ll | (3ll << 3) | (2ll << 6))
/* [first, target, sibling gate, cap-2 children]. No Arc or token. */
#define FS_PAIR_ROLES (FS_SCOPE_DRAIN | 1ll | (4ll << 3) | (2ll << 6))
/* Unlinked two-channel dependency, never a parent or token holder. */
#define FS_PAIR_TARGET_ROLES (FS_SCOPE_DRAIN | (1ll << 3) | (2ll << 6))
/* [ready, selves, children, answer]. Only slot zero is an await. */
#define FS_ANCESTOR_ROLES (FS_SCOPE_DRAIN | 1ll | (3ll << 3) | (4ll << 6))
/* [first, left, seeded pipe, output], plus the existing seed value. */
#define FS_SELECT_ROLES (FS_SCOPE_DRAIN | 1ll | (3ll << 3))
/* Plain Task parent: no transport, owner or token. The exact four
 * existing Task identities and the local entry are the entire permit. */
#define FS_SCHEDULED_ROLES FS_SCOPE_DRAIN
/* [delay, shared, effects, report]. No Task argument, token or seed. */
#define FS_LOCAL_DEADLINE_ROLES (FS_SCOPE_DRAIN | 1ll | (4ll << 3) | (3ll << 6) | (2ll << 9))

fs_ptr wang_task_ctx_new(fs_i64 n, fs_i64 a0, fs_i64 a1, fs_i64 a2, fs_i64 a3) {
    if (n == FS_SCOPE_TAG) {
        FsScopeContext *scope = (FsScopeContext *)wang_rt_alloc(sizeof(FsScopeContext));
        if (!scope) return 0;
        wang_memset(scope, 0, sizeof(*scope));
        scope->tag = FS_SCOPE_TAG;
        scope->args[0] = a0;
        scope->args[1] = a1;
        scope->args[2] = a2;
        scope->args[3] = a3;
        return scope;
    }
    fs_i64 *ctx = (fs_i64 *)wang_rt_alloc(5 * sizeof(fs_i64));
    if (ctx == 0) {
        return 0;
    }
    ctx[0] = n;
    ctx[1] = a0;
    ctx[2] = a1;
    ctx[3] = a2;
    ctx[4] = a3;
    return (fs_ptr)ctx;
}

enum { FS_TASK_LINKED = 1, FS_TASK_FALLIBLE = 2, FS_TASK_HANDOFF = 4, FS_TASK_SIBLING = 8, FS_TASK_GATE = 16 };
enum { FS_SCOPE_NONE, FS_SCOPE_OPEN, FS_SCOPE_BOUND, FS_SCOPE_SENT,
       FS_DRAIN_WAIT, FS_DRAIN_BOUND, FS_DRAIN_SENT, FS_DRAIN_LEAF,
       FS_PAIR_NEXT, FS_PAIR_BOUND, FS_PAIR_SIBLING, FS_PAIR_TARGET, FS_BRANCH_WAIT, FS_BRANCH_BOUND,
       FS_SELF_ACCEPTED, FS_ANCESTOR_CHILD, FS_SEED_TAKEN, FS_SELECT_PUBLISHED,
       FS_SELECT_CHILD, FS_SELECT_MARKED, FS_LOCAL_DEADLINE_CHILD };

enum { FS_ROLE_TARGET = 0, FS_ROLE_HANDOFF = 3, FS_ROLE_EFFECTS = 6, FS_ROLE_OWNER = 9 };

static fs_i64 fs_scope_role(const FsScopeContext *ctx, unsigned shift) {
    unsigned index = (unsigned)(ctx->roles >> shift) & 7u;
    return index >= 1 && index <= 4 ? ctx->args[index - 1] : 0;
}

/* Never block a root on duplicate publication. The single-use identity
 * is installed before CreateThread and consumed under this channel's lock.
 * No Task registry scan and no dereference of the supplied word. */
static fs_i64 fs_self_offer(FsChan *ch, fs_i64 value) {
    if (!value || fs_cur_task()) return 0;
    EnterCriticalSection((fs_ptr)ch->cs);
    int ok = !ch->closed && !ch->len && ch->self_parent == value;
    if (ok) {
        ch->self_parent = 0;
        ch->data[0] = value;
        ch->len = 1;
    }
    LeaveCriticalSection((fs_ptr)ch->cs);
    if (ok) fs_channel_notify_selectors();
    return ok;
}

/* Called with the self channel locked; only the receiving worker mutates
 * its own phase. The worker must actually consume the original handle. */
static int fs_self_accept(FsChan *ch, fs_i64 value) {
    FsTaskRec *parent = fs_cur_task();
    if (!parent || parent->detached || parent->scope_phase != FS_SCOPE_OPEN ||
        (fs_i64)(fs_size_t)parent != value || !parent->ctx) return 0;
    FsScopeContext *ctx = (FsScopeContext *)parent->ctx;
    if (ctx->roles != FS_ANCESTOR_ROLES || fs_chan(ctx->args[1]) != ch) return 0;
    parent->scope_phase = FS_SELF_ACCEPTED;
    return 1;
}

/* Locked by the consuming Receive. The root must not be able to
 * mistake an unconsumed seed, even in a closed pipe, for the observer. */
static int fs_select_take(FsChan *ch, fs_i64 value) {
    FsTaskRec *task = fs_cur_task();
    if (!task || task->detached || task->scope_phase != FS_SCOPE_OPEN || !task->ctx) return 0;
    FsScopeContext *ctx = (FsScopeContext *)task->ctx;
    if (ctx->roles != FS_SELECT_ROLES || ctx->seed != value || fs_chan(ctx->args[2]) != ch) return 0;
    task->scope_phase = FS_SEED_TAKEN;
    ch->private_handoff = FS_PRIVATE_OBSERVER;
    return 1;
}

/* The only observer handoff has committed. Send the real 10 even if a
 * synchronous capacity rejection has already retired that observer. */
static fs_i64 fs_select_ack(FsChan *ch, fs_i64 value) {
    FsTaskRec *task = fs_cur_task();
    if (!task || task->scope_phase != FS_SELECT_PUBLISHED || value != 10 || !task->ctx) return 0;
    FsScopeContext *ctx = (FsScopeContext *)task->ctx;
    if (ctx->roles != FS_SELECT_ROLES || !ctx->child || fs_chan(ctx->args[3]) != ch) return 0;
    EnterCriticalSection(ch->cs);
    int missing = ch->private_handoff == FS_MISSING_MARKER;
    int ok = !ch->closed && !ch->len && (missing || ch->private_handoff == FS_PENDING_ACK);
    if (ok) {
        ch->data[ch->head] = value;
        ch->len = 1;
        if (missing) ch->closed = 1;
        else {
            ch->private_handoff = FS_AWAIT_MARKER;
            ch->self_parent = ctx->child;
        }
        task->scope_phase = FS_SCOPE_SENT;
    }
    LeaveCriticalSection(ch->cs);
    if (ok) fs_channel_notify_selectors();
    return ok;
}

static fs_i64 fs_select_marker(FsChan *ch, fs_i64 value) {
    FsTaskRec *task = fs_cur_task();
    if (!task || task->scope_phase != FS_SELECT_CHILD || value != 1) return 0;
    EnterCriticalSection(ch->cs);
    int ok = !ch->closed && !ch->len && ch->private_handoff == FS_AWAIT_MARKER &&
        ch->self_parent == (fs_i64)(fs_size_t)task;
    if (ok) {
        ch->data[ch->head] = value;
        ch->len = 1;
        ch->self_parent = 0;
        ch->private_handoff = 0; /* subsequent arm and join markers are ordinary TrySend */
        task->scope_phase = FS_SELECT_MARKED;
    }
    LeaveCriticalSection(ch->cs);
    if (ok) fs_channel_notify_selectors();
    return ok;
}

/* Called after retirement and outside the heap lock. Never send a
 * synthetic marker, close another channel or retract a committed handle. */
static void fs_select_missing(FsChan *out, FsTaskRec *observer) {
    EnterCriticalSection(out->cs);
    if (out->private_handoff == FS_PENDING_ACK) out->private_handoff = FS_MISSING_MARKER;
    else if (out->private_handoff == FS_AWAIT_MARKER &&
             out->self_parent == (fs_i64)(fs_size_t)observer) {
        out->self_parent = 0;
        out->closed = 1;
    }
    LeaveCriticalSection(out->cs);
    fs_channel_notify_selectors();
}

static fs_i64 fs_scope_publish(FsChan *ch, fs_i64 child) {
    FsTaskRec *parent = fs_cur_task();
    if (!parent || parent->detached ||
        (parent->scope_phase != FS_SCOPE_BOUND && parent->scope_phase != FS_PAIR_BOUND)) return 0;
    FsScopeContext *ctx = (FsScopeContext *)parent->ctx;
    int pair = ctx->roles == FS_PAIR_ROLES;
    if (!child || child != ctx->child || fs_chan(fs_scope_role(ctx, FS_ROLE_HANDOFF)) != ch ||
        ((pair || ctx->roles == FS_LOCAL_DEADLINE_ROLES) && fs_task_should_stop()) ||
        !fs_channel_offer(ch, child)) return 0;
    /* Commit is irreversible even if the receiver consumes immediately.
     * Never use queue length to choose the next publication. */
    if (pair) ctx->child = 0;
    parent->scope_phase = ctx->roles == FS_SELECT_ROLES ? FS_SELECT_PUBLISHED :
        pair && parent->scope_phase == FS_SCOPE_BOUND ? FS_PAIR_NEXT : FS_SCOPE_SENT;
    return 1;
}

static fs_i64 fs_drain_announce(FsChan *ch, fs_i64 value) {
    FsTaskRec *parent = fs_cur_task();
    if (!parent || parent->scope_phase != FS_DRAIN_BOUND || value != 1) return 0;
    FsResume *frame = parent->active_drain;
    if (!frame || frame->task != parent || !frame->delegated_leaf ||
        fs_chan(frame->slots[2]) != ch || fs_task_should_stop() || !fs_channel_offer(ch, value)) return 0;
    parent->scope_phase = FS_DRAIN_SENT;
    return 1;
}

static int fs_pair_fresh_gate(fs_i64 handle) {
    FsChan *gate = fs_chan(handle);
    if (!gate) return 0;
    EnterCriticalSection((fs_ptr)gate->cs);
    int unused = gate->cap == 1 && !gate->len && !gate->closed && !gate->private_handoff;
    LeaveCriticalSection((fs_ptr)gate->cs);
    return unused;
}

/* Reserve the already filled pipe and still empty output. No scheduler
 * lock is held while entering either channel. Only the checked root owns
 * these channels until the parent dispatch actually succeeds. */
static FsChan *fs_select_reserve(FsScopeContext *ctx) {
    if (ctx->token || ctx->sibling_entry || !ctx->seed || !ctx->seeded_entry) return 0;
    fs_i64 values[] = {ctx->args[0], ctx->args[1], ctx->seed, ctx->args[2], ctx->args[3]};
    for (int i = 0; i < 5; ++i) {
        if (!values[i]) return 0;
        for (int j = 0; j < i; ++j) if (values[i] == values[j]) return 0;
    }
    fs_heap_enter();
    int valid = 1;
    for (int i = 0; i < 3; ++i) {
        FsTaskRec *target = fs_task_registry;
        while (target && target != (FsTaskRec *)(fs_size_t)values[i]) target = target->registry_next;
        if (!target || target->parent || target->tok || target->detached || target->done ||
            !target->thread || target->scope_phase != FS_SCOPE_NONE) { valid = 0; break; }
    }
    fs_heap_leave();
    if (!valid) return 0;
    FsChan *pipe = fs_chan(values[3]), *out = fs_chan(values[4]);
    EnterCriticalSection(pipe->cs);
    valid = pipe->cap == 1 && pipe->len == 1 && !pipe->closed &&
            !pipe->private_handoff && pipe->data[pipe->head] == ctx->seed;
    LeaveCriticalSection(pipe->cs);
    if (!valid) return 0;
    EnterCriticalSection(out->cs);
    valid = out->cap == 3 && !out->len && !out->closed && !out->private_handoff;
    if (valid) out->private_handoff = FS_PENDING_ACK;
    LeaveCriticalSection(out->cs);
    if (!valid) return 0;
    pipe->private_handoff = FS_PRIVATE_SEED;
    return pipe;
}

static FsChan *fs_reserve_handoff(fs_i64 handoff, int pair, int drain) {
    /* The checker proves a fresh private Channel<Task> or announcement.
     * Do not reserve a closed, full, aliased or previously used handoff. */
    FsChan *ch = fs_chan(handoff);
    EnterCriticalSection((fs_ptr)ch->cs);
    int available = ch->cap == (pair ? 2 : 1) && !ch->len && !ch->closed && !ch->private_handoff;
    if (available) ch->private_handoff = drain ? FS_PRIVATE_ANNOUNCEMENT : FS_PRIVATE_OBSERVER;
    LeaveCriticalSection((fs_ptr)ch->cs);
    return available ? ch : 0;
}

/* The checked caller owns the empty channels until dispatch. Do not
 * dereference a substituted Task as a channel, or acquire channel locks
 * while holding the task registry gate. */
static FsChan *fs_local_deadline_reserve(const FsScopeContext *ctx) {
    /* The certified 60 s duration is a value, never the service handle. */
    if (ctx->token || ctx->sibling_entry || ctx->seed || !ctx->seeded_entry ||
        ctx->args[0] != 60000) return 0;
    for (int i = 1; i < 4; ++i) {
        if (!ctx->args[i]) return 0;
        for (int j = 0; j < i; ++j) if (ctx->args[i] == ctx->args[j]) return 0;
    }
    fs_heap_enter();
    for (FsTaskRec *t = fs_task_registry; t; t = t->registry_next) {
        fs_i64 handle = (fs_i64)(fs_size_t)t;
        if (handle == ctx->args[1] || handle == ctx->args[2] || handle == ctx->args[3]) {
            fs_heap_leave();
            return 0;
        }
    }
    fs_heap_leave();
    if (!fs_pair_fresh_gate(ctx->args[2])) return 0;
    return fs_reserve_handoff(ctx->args[3], 0, 0);
}

static FsChan *fs_scope_reserve(FsScopeContext *ctx) {
    if (!ctx || ctx->tag != FS_SCOPE_TAG || ctx->child || ctx->release_only) return 0;
    if (ctx->roles == FS_SELECT_ROLES) return fs_select_reserve(ctx);
    if (ctx->roles == FS_LOCAL_DEADLINE_ROLES) return fs_local_deadline_reserve(ctx);
    if (ctx->seed || ctx->seeded_entry) return 0;
    int drain = ctx->roles == FS_DRAIN_ROLES;
    int pair = ctx->roles == FS_PAIR_ROLES;
    int ancestor = ctx->roles == FS_ANCESTOR_ROLES;
    if (!ancestor && !pair && !drain && (fs_u64)ctx->roles >= (fs_u64)FS_SCOPE_DRAIN) return 0;
    if (pair != !!ctx->sibling_entry || (pair && !ctx->args[2])) return 0;
    unsigned width = ancestor || pair || ((ctx->roles >> FS_ROLE_OWNER) & 7u) ? 4u : 3u;
    /* Additional fixed role: selves at slot 1 or sibling gate at slot 2. */
    unsigned seen = ancestor ? (1u << 2) : pair ? (1u << 3) : 0u;
    for (unsigned i = 0; i < (ancestor || pair ? 3u : width); ++i) {
        unsigned role = (unsigned)(ctx->roles >> (3 * i)) & 7u;
        if (!role || role > width || (seen & (1u << role)) || !ctx->args[role - 1]) return 0;
        seen |= 1u << role;
    }
    if (width == 3 && (ctx->args[3] || (ctx->roles & FS_SCOPE_TOKEN))) return 0;
    if (ctx->roles & FS_SCOPE_TOKEN) {
        if (ctx->token <= 0 || (ctx->token & 7)) return 0;
    } else if (ctx->token) return 0;
    fs_i64 target = fs_scope_role(ctx, FS_ROLE_TARGET);
    fs_i64 handoff = fs_scope_role(ctx, FS_ROLE_HANDOFF);
    fs_i64 effects = fs_scope_role(ctx, FS_ROLE_EFFECTS);
    fs_i64 owner = fs_scope_role(ctx, FS_ROLE_OWNER);
    if (owner && (owner == target || owner == handoff || owner == effects)) return 0;
    if (target == handoff || effects == handoff || effects == target) return 0;
    if (pair && (ctx->args[2] == target || ctx->args[2] == effects || ctx->args[2] == handoff)) return 0;
    if (ancestor && (!ctx->args[1] || ctx->args[1] == target ||
        ctx->args[1] == effects || ctx->args[1] == handoff)) return 0;
    fs_heap_enter();
    FsTaskRec *known = fs_task_registry;
    while (known && known != (FsTaskRec *)(fs_size_t)target) known = known->registry_next;
    if (ancestor && known && (!known->done || known->terminal_failed || known->terminal_cancelled)) known = 0;
    if ((drain || pair) && known) {
        /* main already joined the first Task. Slot 1 must be an actual
         * independent target, not an unverified pair of machine words. */
        if (!known->done || known->terminal_failed || known->terminal_cancelled) known = 0;
        else {
            known = fs_task_registry;
            while (known && known != (FsTaskRec *)(fs_size_t)effects) known = known->registry_next;
        }
    }
    if (pair && known && (known->scope_phase != FS_PAIR_TARGET || known->parent || known->tok)) known = 0;
    fs_heap_leave();
    if (!known || (pair && !fs_pair_fresh_gate(ctx->args[2]))) return 0;
    if (ancestor && (!fs_pair_fresh_gate(ctx->args[1]) || !fs_pair_fresh_gate(effects))) return 0;
    return fs_reserve_handoff(handoff, pair, drain);
}

static fs_i64 fs_task_start(fs_i64 entry, fs_ptr ctx, fs_i32 detached, fs_i64 tok, int mode) {
    FsTaskRec *t = (FsTaskRec *)wang_rt_alloc(sizeof(FsTaskRec));
    if (t == 0) {
        return 0;
    }
    /* Allocate the TLS slot before any worker starts, not competitively
     * inside the trampolines. Freestanding workers have one task each. */
    fs_heap_enter();
    if (fs_task_tls == 0xFFFFFFFFu) fs_task_tls = TlsAlloc();
    t->worker_id = fs_next_worker_id++;
    fs_heap_leave();
    if (fs_task_tls == 0xFFFFFFFFu) {
        wang_rt_free(t);
        return 0;
    }
    t->entry = (fs_task_entry)(fs_size_t)entry;
    t->ctx = ctx;
    t->done = 0;
    t->requested = 0;
    t->terminal_cancelled = 0;
    t->tok = tok;
    t->detached = detached;
    FsTaskRec *parent = (mode & FS_TASK_LINKED) ? fs_cur_task() : 0;
    t->parent = parent != 0 && !parent->detached ? parent : 0;
    t->children = 0;
    t->body_finished = 0;
    t->child_cancelled = 0;
    t->fallible = (mode & FS_TASK_FALLIBLE) != 0;
    t->scope_phase = (mode & FS_TASK_HANDOFF) ? FS_SCOPE_OPEN :
        (mode & FS_TASK_SIBLING) ? FS_PAIR_SIBLING : (mode & FS_TASK_GATE) ? FS_PAIR_TARGET : FS_SCOPE_NONE;
    t->active_drain = 0;
    t->body_failed = 0;
    t->child_failed = 0;
    t->terminal_failed = 0;
    t->deadline_reason = 0;
    t->root_deadline = 0;
    t->unit_observed = 0;
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    t->serial = 0;
#endif
    t->i32_pins = 0;
    t->i32_staged = 0;
    t->i32_value = 0;
    t->waiters = 0;

    t->registry_next = 0;
    /* All channels here are fresh and exclusive: configure before any
     * worker or the launching driver can use the self transport. */
    FsScopeContext *scope = mode & FS_TASK_HANDOFF ? (FsScopeContext *)ctx : 0;
    FsChan *selves = scope && scope->roles == FS_ANCESTOR_ROLES ? fs_chan(scope->args[1]) : 0;
    if (selves) {
        selves->self_parent = (fs_i64)(fs_size_t)t;
        selves->private_handoff = FS_PRIVATE_SELF;
    }
    /* Publish the thread handle and parent ticket before completion. */
    fs_heap_enter();
    t->thread = CreateThread(0, 0, (fs_ptr)fs_task_tramp, (fs_ptr)t, 0, 0);
    if (t->thread == 0) {
        fs_heap_leave();
        if (selves) {
            selves->private_handoff = 0;
            selves->self_parent = 0;
        }
        wang_rt_free(t);
        return 0;
    }
    ++fs_pending_workers;
    if (!detached) {
        t->registry_next = fs_task_registry;
        fs_task_registry = t;
    }
    if (t->parent != 0) t->parent->children++;
    fs_heap_leave();
    return detached ? 1 : (fs_i64)(fs_size_t)t;
}

fs_i64 wang_task_spawn(fs_i64 e, fs_i64 ctx, fs_i64 tok) {
    return fs_task_start(e, (fs_ptr)(fs_size_t)ctx, 0, tok, 0);
}

/* Heap gate held. The discarded child borrows a live independent
 * dependency at slot two; all three other operands already succeeded.
 * No channel state is examined, acquired or released on this path. */
static int fs_scheduled_inputs(const FsScopeContext *ctx) {
    if (ctx->tag != FS_SCOPE_TAG || ctx->roles != FS_SCHEDULED_ROLES || ctx->token ||
        ctx->child || ctx->release_only || ctx->sibling_entry || ctx->seed || !ctx->seeded_entry) return 0;
    for (int i = 0; i < 4; ++i) {
        fs_i64 handle = ctx->args[i];
        for (int j = 0; j < i; ++j) if (handle == ctx->args[j]) return 0;
        FsTaskRec *t = fs_task_registry;
        while (t && t != (FsTaskRec *)(fs_size_t)handle) t = t->registry_next;
        if (!t || t->parent || t->tok || t->detached || t->requested) return 0;
        if (i == 2) {
            if (t->done || t->body_finished || !t->thread) return 0;
        } else if (!t->done || t->terminal_failed || t->terminal_cancelled) return 0;
    }
    return 1;
}

fs_i64 wang_task_spawn_scoped(fs_i64 e, fs_i64 ctx, fs_i64 tok) {
    /* Public tokens are aligned arena addresses or zero. Consume the
     * compiler-only -1 discriminator here, never as a cancellation token. */
    if (tok != FS_SCOPE_TAG) {
        FsTaskRec *parent = fs_cur_task();
        if (!parent || parent->scope_phase == FS_SCOPE_NONE)
            return fs_task_start(e, (fs_ptr)(fs_size_t)ctx, 0, tok, FS_TASK_LINKED);
        /* One certified ordinary linked sibling uses the normal one-slot
         * thunk, never a tagged context and never a token or detached job. */
        if (parent->scope_phase != FS_PAIR_NEXT || !ctx || tok || parent->detached) return 0;
        FsScopeContext *pair = (FsScopeContext *)parent->ctx;
        fs_i64 *args = (fs_i64 *)(fs_size_t)ctx;
        if (!pair || pair->roles != FS_PAIR_ROLES || e != pair->sibling_entry || pair->child ||
            args[0] != 1 || args[1] != pair->args[2] || args[2] || args[3] || args[4]) return 0;
        fs_i64 sibling = fs_task_should_stop() ? 0 :
            fs_task_start(e, args, 0, 0, FS_TASK_LINKED | FS_TASK_SIBLING);
        if (!sibling) {
            wang_rt_free(args);
            return 0;
        }
        pair->child = sibling;
        parent->scope_phase = FS_PAIR_BOUND;
        return sibling;
    }
    FsScopeContext *args = (FsScopeContext *)(fs_size_t)ctx;
    if (args && args->tag == FS_SCOPE_TAG && args->roles == FS_SCHEDULED_ROLES) {
        fs_heap_enter();
        int valid = e && !fs_cur_task() && fs_scheduled_inputs(args);
        fs_heap_leave();
        /* The checked source says Task.Launch, not LaunchScoped. Only
         * its child is linked. Consume the tag, never install a token. */
        fs_i64 owner = valid ? fs_task_start(e, args, 0, 0, FS_TASK_HANDOFF) : 0;
        if (!owner) wang_rt_free(args);
        return owner;
    }
    if (args && args->tag == FS_SCOPE_TAG && args->roles == FS_PAIR_TARGET_ROLES) {
        int valid = e && !fs_cur_task() && !args->token && !args->sibling_entry && !args->seed && !args->seeded_entry &&
            !args->child && !args->release_only && !args->args[2] && !args->args[3] &&
            args->args[0] != args->args[1] && fs_pair_fresh_gate(args->args[0]) &&
            fs_pair_fresh_gate(args->args[1]);
        fs_i64 target = valid ? fs_task_start(e, args, 0, 0, FS_TASK_GATE) : 0;
        if (!target) wang_rt_free(args);
        return target;
    }
    FsChan *handoff = e && !fs_cur_task() ? fs_scope_reserve(args) : 0;
    /* LaunchWith observes a token but is not linked to a caller. Its own
     * observer is linked normally, and sees cancellation through ancestry. */
    fs_i64 handle = handoff ? fs_task_start(e, args, 0, args->token,
        FS_TASK_HANDOFF | (args->token ? 0 : FS_TASK_LINKED)) : 0;
    if (!handle) {
        if (handoff) {
            handoff->private_handoff = 0;
            if (args->roles == FS_SELECT_ROLES) fs_chan(args->args[3])->private_handoff = 0;
        }
        wang_rt_free(args); /* caller still owns any speculative Arc retain */
    }
    return handle;
}

fs_i64 wang_task_spawn_fallible(fs_i64 e, fs_i64 ctx, fs_i64 tok) {
    return fs_task_start(e, (fs_ptr)(fs_size_t)ctx, 0, tok, FS_TASK_LINKED | FS_TASK_FALLIBLE);
}

/* Used only by the compiler-verified ordinary zero-capture leaf. */
fs_i64 wang_task_spawn_checked_leaf(fs_i64 e, fs_i64 ctx) {
    return fs_task_start(e, (fs_ptr)(fs_size_t)ctx, 0, 0, FS_TASK_FALLIBLE);
}

fs_i64 wang_task_spawn_detached(fs_i64 e, fs_i64 ctx) {
    return fs_task_start(e, (fs_ptr)(fs_size_t)ctx, 1, 0, 0);
}

static void fs_dispatch_resumes(FsResume *ready);

fs_i64 wang_task_cancel(fs_i64 h);

/* No user or generated release callback executes under the heap lock. A 2
 * delivery enters only the generated capture release block, never the body. */
static void fs_resume_discard(FsResume *frame, int failed, FsResume **ready) {
    FsTaskRec *task = frame->task;
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    if (task->serial) {
        fs_heap_enter();
        fs_serial_retire_locked(frame, failed, ready);
        fs_heap_leave();
        return;
    }
#endif
    int admitted = frame->admitted;
    fs_i64 wake = 0;
    FsChan *missing = task->scope_phase == FS_SELECT_CHILD ? fs_chan(frame->slots[3]) : 0;
    if (task->scope_phase == FS_DRAIN_WAIT || task->scope_phase == FS_DRAIN_BOUND) {
        /* The callback is no longer active. Retire the unpublished edge
         * before waking main. An independently owned target is not a leaf. */
        if (frame->delegated_leaf) wang_task_cancel(frame->delegated_leaf);
        wake = frame->slots[2];
    }
    FsTaskRec *observed = frame->observed_i32;
    /* A synchronous capacity rejection can run release on the registering
     * worker. Never lend a Ready callback's authority to that drop arm. */
    FsTaskRec *caller = task->scope_phase == FS_DRAIN_LEAF ? fs_cur_task() : 0;
    FsResume *saved = caller ? caller->active_drain : 0;
    if (saved) caller->active_drain = 0;
    frame->entry(frame->slots, frame->pc, 2);
    if (saved) caller->active_drain = saved;
    wang_rt_free(frame);
    fs_heap_enter();
    if (observed) fs_release_i32(observed); /* observer, including early cancellation */
    /* An observer branch never owns the transport. Missing its required
     * Ready start fails only that branch, not an unrelated sibling. */
    task->body_failed |= failed || ((wake || task->scope_phase == FS_BRANCH_WAIT) &&
                                    !fs_task_cancel_requested(task));
    task->scope_phase = FS_SCOPE_NONE;
    if (admitted) --fs_live_resume;
    fs_task_finish(task, ready);
    if (wake || missing) {
        fs_heap_leave();
        if (missing) fs_select_missing(missing, task);
        else wang_channel_close(wake);
        fs_heap_enter();
    }
    if (admitted) --fs_pending_workers;
    fs_heap_leave();
}

static void fs_resume_discard_batch(FsResume *discard) {
    FsResume *ready = 0;
    while (discard != 0) {
        FsResume *next = discard->next;
        fs_resume_discard(discard, 0, &ready);
        discard = next;
    }
    fs_dispatch_resumes(ready);
}

/* Caller owns the heap gate, and there is no predecessor callback that can
 * still use the intrusive link. A closed target bypasses the wait list. */
static int fs_produces_deadline(fs_u64 targets) {
    return targets == WANG_RESUME_PRODUCED_DEADLINE || targets == WANG_RESUME_UNIT_DEADLINE;
}

static FsTaskRec *fs_resume_target(FsResume *frame) {
    if (frame->targets == WANG_RESUME_PRODUCED_I32) return frame->observed_i32;
    if (fs_produces_deadline(frame->targets)) {
        return (FsTaskRec *)(fs_size_t)frame->slots[WANG_RESUME_DEADLINE_SLOT];
    }
    return (FsTaskRec *)(fs_size_t)frame->slots[wang_resume_selected_slot(frame->targets, (unsigned)frame->pc, frame->remaining)];
}

static int fs_unit_counted(fs_u64 targets, fs_i64 sites, fs_u64 edges) {
    if (sites != 3 || edges != WANG_UNIT_RANGE_EDGES) return 0;
    if (fs_unit_alternating(targets)) return 1;
    if ((targets & ~(WANG_UNIT_TRIP_MASK | WANG_UNIT_GUARDED_BREAK |
                     WANG_UNIT_WRITER_MASK)) != WANG_RESUME_UNIT_CHAIN) return 0;
    fs_u64 writer = targets & WANG_UNIT_WRITER_MASK;
    if (writer && (!(targets & WANG_UNIT_GUARDED_BREAK) ||
        (writer != WANG_UNIT_I32_SUM && writer != WANG_UNIT_U8_SUM))) return 0;
    unsigned trips = (unsigned)WANG_RESUME_TRIPS(targets);
    return trips != 0 && trips <= WANG_RESUME_MAX_TRIPS;
}

/* Physical frame indices, not general mutable-slot selectors. The
 * caller first authenticates the entire counted route. */
static unsigned fs_counted_writer(fs_u64 targets) {
    fs_u64 writer = targets & WANG_UNIT_WRITER_MASK;
    return writer == WANG_UNIT_I32_SUM ? 6 : writer == WANG_UNIT_U8_SUM ? 7 : 0;
}

/* Entry and self-rearm see the same epoch relation: only a successful
 * PC2->2 consumes a unit. Check it before linking or claiming a result,
 * even for the step that is already terminal on every later iteration. */
static int fs_counted_epoch(FsResume *f) {
    if (!fs_unit_counted(f->targets, f->sites, f->edges) || !f->admitted ||
        !f->task || f->task->scope_phase != FS_SCOPE_NONE) return 0;
    unsigned trips = (unsigned)WANG_RESUME_TRIPS(f->targets);
    if (f->remaining >= trips) return 0;
    fs_i64 index = trips - 1u - f->remaining;
    fs_i64 *spill = f->slots + WANG_RESUME_CAPTURES;
    fs_i64 mask = spill[WANG_RESUME_SPILLS];
    unsigned writer = fs_counted_writer(f->targets);
    int signed_sum = writer == 6;
    int selected = fs_unit_alternating(f->targets);
    if ((signed_sum && !selected) != (f->slots[3] == 0)) return 0;
    if (selected && (!f->slots[0] || !f->slots[1] || !f->slots[2] ||
        f->slots[1] == f->slots[2] || (f->targets == WANG_UNIT_PARITY && f->task->parent))) return 0;
    if (f->pc == 1) return !index && !mask && !spill[0] && !spill[1] && !spill[2] && !spill[3];
    if ((fs_u64)spill[1] > 1) return 0;
    /* The emitter normalizes every store. Never truncate a forged word.
     * In both signed profiles bit two is a scalar, not an owner. */
    if (signed_sum) {
        if (spill[2] < -2147483648ll || spill[2] > 2147483647ll || spill[3]) return 0;
    } else if (spill[2] != f->slots[3] || (writer == 7 && (fs_u64)spill[3] > 255)) return 0;
    if (f->pc == 2) return mask == (signed_sum ? 7 : 15) && spill[0] == index;
    if (f->pc != 3 || mask != (signed_sum ? 6 : 14)) return 0;
    /* The natural exit wrote N. A guarded break did not increment. */
    return (!f->remaining && spill[0] == trips)
        || ((f->targets & WANG_UNIT_GUARDED_BREAK) && spill[0] == index);
}

static int fs_unit_graph(fs_u64 targets, fs_i64 sites, fs_u64 edges) {
    return (targets == WANG_UNIT_GRAPH_OWNER && sites == 8 && edges == WANG_UNIT_GRAPH_OWNER_EDGES)
        || (targets == WANG_UNIT_GRAPH_LAST && sites == 7 && edges == WANG_UNIT_GRAPH_EDGES)
        || (targets == WANG_UNIT_NESTED_OWNER && sites == 8 && edges == WANG_UNIT_NESTED_OWNER_EDGES)
        || (targets == WANG_UNIT_NESTED_LAST && sites == 7 && edges == WANG_UNIT_NESTED_EDGES);
}

/* Validate the incoming epoch before touching even an already settled
 * target. A rejected second decision cannot publish a partial owner set.
 * The generated callback remains the sole owner of all retain/release ops. */
static int fs_graph_epoch(FsResume *frame) {
    fs_i64 pc = frame->pc;
    int serial_owner = frame->targets == WANG_UNIT_GRAPH_OWNER;
    int nested_owner = frame->targets == WANG_UNIT_NESTED_OWNER;
    fs_i64 expected;
    if (nested_owner || frame->targets == WANG_UNIT_NESTED_LAST) {
        /* The inner scalar group is live at 3,4,5 only. PC6 skipped it;
         * PC7 sees the same roots on either path. PC8 adds bit six. */
        int inner = pc >= 3 && pc <= 5;
        expected = pc == 1 ? 0 : nested_owner ? (inner ? 63 : pc == 8 ? 71 : 7) : inner ? 7 : 1;
    } else {
        expected = pc == 1 ? 0 : pc <= 4 ? (serial_owner ? 7 : 1) :
            !serial_owner ? 3 : pc <= 7 ? 63 : 127;
    }
    fs_i64 *spill = frame->slots + WANG_RESUME_CAPTURES;
    if (spill[WANG_RESUME_SPILLS] != expected) return 0;
    /* Bit four is a shadowing integer in the nested graph, never an Arc.
     * Lexical clones belong to their arm, not to the release-only mask. */
    if ((serial_owner || nested_owner) && (expected & 2) && spill[1] != frame->slots[3]) return 0;
    if (serial_owner && (expected & 16) && spill[4] != frame->slots[3]) return 0;
    return 1;
}

/* Positive: linked/queued. Zero: already cancelled. Negative: selected
 * typed cycle. The latter two return ownership to the caller for discharge
 * OUTSIDE the heap gate. No delivery exists for a refused Unit dependency. */
static int fs_resume_arm(FsResume *frame, FsResume **ready) {
    if ((frame->targets & WANG_RESUME_UNIT_FLAG) &&
        (frame->edges == WANG_UNIT_RANGE_EDGES || WANG_RESUME_ALT_PC(frame->targets)) &&
        !fs_counted_epoch(frame)) return fs_task_cancel_requested(frame->task) ? 0 : -1;
    FsTaskRec *target = fs_resume_target(frame);
    int cycle = 0;
    for (FsTaskRec *scope = frame->task; scope != 0; scope = scope->parent) {
        if (scope == target) { cycle = 1; break; }
    }
    if (fs_unit_graph(frame->targets, frame->sites, frame->edges) && !fs_graph_epoch(frame))
        return fs_task_cancel_requested(frame->task) ? 0 : -1;
    if (frame->sites == 4 && (frame->targets & WANG_RESUME_UNIT_FLAG)) {
        /* Check the branch's root spill epoch before linking, even if
         * the selected target stays dormant forever. The generated thunk
         * checks it again on delivery and owns all initialized drops. */
        fs_i64 mask = frame->pc == 1 ? 0 :
            frame->targets == WANG_UNIT_SELECT_OWNER && frame->task->scope_phase != FS_SELECT_MARKED ? 7 : 1;
        if (frame->slots[WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS] != mask)
            return fs_task_cancel_requested(frame->task) ? 0 : -1;
    }
    if (cycle && (frame->targets & WANG_RESUME_UNIT_FLAG)) {
        return fs_task_cancel_requested(frame->task) ? 0 : -1;
    }
    /* Re-arming clears the last PC's result. A cancelled waiter with a
     * pending target has no delivery: dispatch will only release its frame. */
    frame->delivery = cycle ? FS_RESUME_CYCLE : FS_RESUME_WAITING;
    if (!cycle && target->done) fs_resume_claim(frame, target);
    if (frame->delivery != FS_RESUME_WAITING || fs_task_cancel_requested(frame->task)) {
        frame->next = *ready;
        *ready = frame;
    } else {
        fs_resume_park_locked(frame, target);
    }
    return 1;
}

static fs_i64 fs_deadline_schedule(fs_i64 delay);

/* An existing continuation starts one compiler-selected signed leaf. The
 * caller's PC 0 supplies only its checked argument, never a raw task handle.
 * Allocate the two records before linking; on allocation failure there is
 * no child ticket. Once linked, even rejection follows ordinary cleanup. */
static int fs_start_i32_child(FsResume *caller, fs_i64 argument) {
    if (caller->targets != WANG_RESUME_PRODUCED_I32 || caller->pc != 0 ||
        caller->sites != 1 || caller->observed_i32 ||
        argument < -2147483648ll || argument > 2147483647ll) return 0;
    FsTaskRec *child = (FsTaskRec *)wang_rt_alloc(sizeof(*child));
    if (!child) return 0;
    FsResume *frame = (FsResume *)wang_rt_alloc(sizeof(*frame));
    if (!frame) {
        wang_rt_free(child);
        return 0;
    }
    wang_memset(child, 0, sizeof(*child));
    wang_memset(frame, 0, sizeof(*frame));
    child->fallible = 1;
    child->i32_pins = 2;
    frame->task = child;
    frame->entry = caller->entry;
    frame->targets = WANG_RESUME_PRODUCED_I32;
    frame->pc = -1;
    frame->delivery = FS_RESUME_START;
    frame->slots[0] = argument;

    fs_heap_enter();
    if (caller->task->body_failed || fs_task_cancel_requested(caller->task)) {
        fs_free_unlocked(frame);
        fs_free_unlocked(child);
        fs_heap_leave();
        return 0;
    }
    caller->observed_i32 = child;
    child->parent = caller->task;
    ++caller->task->children;
    int accepted = fs_live_resume < WANG_MAX_RESUMABLE_TASKS;
    if (accepted) {
        frame->admitted = 1;
        ++fs_live_resume;
        ++fs_pending_workers;
    }
    fs_heap_leave();
    FsResume *ready = frame;
    if (!accepted) {
        ready = 0;
        fs_resume_discard(frame, 1, &ready);
    }
    fs_dispatch_resumes(ready);
    return 1;
}

/* Private Unit controls share the existing callback argument. Legacy Join
 * keeps 0/1 and release is always 2. A signed child keeps its own lanes. */
enum { FS_UNIT_READY = 3, FS_UNIT_CANCELLED = 4, FS_UNIT_FAILED = 5 };

static int fs_unit_route(fs_u64 targets, fs_i64 sites, fs_u64 edges) {
    return ((targets == WANG_RESUME_CAPTURED_UNIT || targets == WANG_RESUME_UNIT_DRAIN) &&
            sites == 1 && edges == 0)
        || (targets == WANG_RESUME_CAPTURED_UNIT && sites == 8 && edges == WANG_UNIT_MAXIMUM_EDGES)
        || fs_unit_graph(targets, sites, edges)
        || fs_unit_counted(targets, sites, edges)
        || (sites == 4 && edges == WANG_UNIT_SELECT_EDGES &&
            (targets == WANG_UNIT_SELECT_OWNER || targets == WANG_UNIT_SELECT_LAST))
        || (targets == WANG_RESUME_UNIT_PAIR && sites == 2 && edges == 2)
        || (sites == 3 && edges == WANG_UNIT_CHAIN_EDGES &&
            (targets == WANG_RESUME_UNIT_CHAIN || targets == WANG_RESUME_UNIT_PAIR));
}

/* Only this fully checked graph selects directly on Ready. D1 predicates
 * may have effects and must not be replaced with a status comparison. */
static fs_i64 fs_select_invoke(FsResume *frame, fs_i64 control) {
    FsTaskRec *task = frame->task;
    fs_i64 pc = frame->pc;
    fs_i64 *slots = frame->slots;
    if (task != fs_cur_task() || !task->parent || !frame->admitted || frame->sites != 4 ||
        frame->targets != WANG_UNIT_SELECT_OWNER || frame->edges != WANG_UNIT_SELECT_EDGES ||
        (pc == 1) != (task->scope_phase == FS_SELECT_CHILD)) return -1;
    fs_i64 choice = pc == 1 ? (control == FS_UNIT_READY) : slots[WANG_RESUME_CAPTURES];
    if ((fs_u64)choice > 1 || (pc == 2 && !choice) || (pc == 3 && choice)) return -1;
    fs_i64 captures[4] = {slots[0], slots[1], slots[2], slots[3]};
    fs_i64 action = frame->entry(slots, pc, control);
    for (unsigned i = 0; i < WANG_RESUME_CAPTURES; ++i) {
        if (slots[i] != captures[i]) {
            slots[i] = captures[i]; /* preserve the original private wake obligation */
            action = -1;
        }
    }
    if (!action && fs_task_should_stop()) return 0; /* generated cancellation exit */
    fs_i64 expected = pc == 1 ? (choice ? 2 : 3) : pc == 4 ? 0 : 4;
    if (task->scope_phase != FS_SELECT_MARKED || action != expected ||
        slots[WANG_RESUME_CAPTURES] != choice ||
        slots[WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS] != 1) return -1;
    return action;
}

static fs_i64 fs_counted_invoke(FsResume *frame, fs_i64 control) {
    if (!fs_counted_epoch(frame) || !fs_resume_target(frame) || frame->task != fs_cur_task()) return -1;
    fs_i64 *s = frame->slots;
    fs_i64 pc = frame->pc;
    fs_i64 captures[4] = {s[0], s[1], s[2], s[3]};
    fs_i64 roots[3] = {s[5], s[6], s[7]};
    fs_i64 action = frame->entry(s, pc, control);
    /* The only provisional root update is the certified scalar at PC2.
     * Captures and all other initialized roots must remain unchanged. */
    for (unsigned i = 0; i < WANG_RESUME_CAPTURES; ++i) {
        if (captures[i] != s[i]) {
            s[i] = captures[i];
            action = -1;
        }
    }
    if (pc != 1) {
        unsigned writer = fs_counted_writer(frame->targets);
        for (unsigned i = 0; i < 3; ++i) {
            if (pc == 2 && 5 + i == writer) continue;
            if (roots[i] != s[5 + i]) {
                s[5 + i] = roots[i];
                action = -1;
            }
        }
        fs_i64 *mask = &s[WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS];
        if (writer != 6 && !(*mask & 4)) {
            *mask |= 4; /* held was already initialized */
            action = -1;
        }
    }
    if (pc == 3) return !action && fs_counted_epoch(frame) ? 0 : -1;
    /* Zero from an earlier part is only a generated failure/cancel exit.
     * The dispatcher handles either under the heap gate. */
    return action ? action : -1;
}

static fs_i64 fs_resume_invoke(FsResume *frame) {
    FsResumeDelivery delivery = frame->delivery;
    frame->delivery = FS_RESUME_WAITING; /* the worker owns this one-shot ticket */
    if (frame->targets & WANG_RESUME_UNIT_FLAG) {
        int local = frame->targets == WANG_RESUME_UNIT_DEADLINE;
        if (local) {
            /* No Start projected as a terminal, or bool interpreted as
             * Unit. The actual child slot is installed only after PC0. */
            if (frame->sites != 1 || frame->edges || !frame->task || !frame->entry ||
                !frame->admitted || frame->task != fs_cur_task() ||
                frame->task->scope_phase != (frame->task->parent ? FS_LOCAL_DEADLINE_CHILD : FS_SCOPE_NONE) ||
                frame->observed_i32 || frame->slots[WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS]) return -1;
            if (frame->pc == 0) {
                if (delivery != FS_RESUME_START || frame->slots[WANG_RESUME_DEADLINE_SLOT]) return -1;
                /* The proved duration is delay or delay + 0. Keep signed bits, not
                 * a raw handle, and reject any other production action. */
                fs_i64 expected = (fs_i64)(fs_u32)frame->slots[0] + 1;
                fs_i64 action = frame->entry(frame->slots, 0, 0);
                return action == expected ? action : -1;
            }
            if (frame->pc != 1 || !frame->slots[WANG_RESUME_DEADLINE_SLOT]) return -1;
        }
        if ((!local && !fs_unit_route(frame->targets, frame->sites, frame->edges)) ||
            frame->pc < 1 || frame->pc > frame->sites || !frame->entry ||
            frame->observed_i32) return -1;
        /* Counted delivery checks the cursor and remaining budget in
         * fs_counted_invoke. Never shift parity by an unchecked epoch. */
        if (frame->edges != WANG_UNIT_RANGE_EDGES && !fs_resume_target(frame)) return -1;
        fs_i64 control;
        switch (delivery) {
        case FS_RESUME_COMPLETED: control = FS_UNIT_READY; break;
        case FS_RESUME_CANCELLED: control = FS_UNIT_CANCELLED; break;
        case FS_RESUME_FAILED: control = FS_UNIT_FAILED; break;
        default: return -1; /* no cycle, Start or replay is a Unit terminal */
        }
        if (frame->edges == WANG_UNIT_RANGE_EDGES) return fs_counted_invoke(frame, control);
        if (frame->task && (frame->task->scope_phase == FS_SELECT_CHILD ||
            frame->task->scope_phase == FS_SELECT_MARKED)) return fs_select_invoke(frame, control);
        if (frame->targets == WANG_RESUME_UNIT_DRAIN) {
            FsTaskRec *owner = frame->task;
            if (!owner || owner != fs_cur_task() || owner->active_drain ||
                frame->delegated_leaf || !frame->admitted) return -1;
            if (owner->scope_phase == FS_ANCESTOR_CHILD) {
                /* Same physical slots as a drain, but NO Ready-site launch
                 * permit. Slot one is only a synchronous Join operand. */
                if (!owner->parent || (fs_i64)(fs_size_t)owner->parent != frame->slots[1] ||
                    !frame->slots[2] || frame->pc != 1) return -1;
                return frame->entry(frame->slots, frame->pc, control);
            }
            int phase = frame->slots[2] ? FS_DRAIN_WAIT : FS_BRANCH_WAIT;
            if (owner->scope_phase != phase) return -1;
            if (control == FS_UNIT_READY) owner->active_drain = frame;
            fs_i64 action = frame->entry(frame->slots, frame->pc, control);
            owner->active_drain = 0;
            return action;
        }
        return frame->entry(frame->slots, frame->pc, control);
    }
    if (frame->targets == WANG_RESUME_PRODUCED_I32) {
        if (delivery == FS_RESUME_START) {
            if (frame->pc == -1) {
                /* The observer may release its pin concurrently; validate
                 * only the producer frame's immutable shape here. */
                if (frame->sites != 0 || frame->observed_i32) return -1;
            } else if (frame->pc != 0 || frame->sites != 1 || frame->observed_i32) return -1;
        } else if (frame->pc != 1 || frame->sites != 1 || !frame->observed_i32 ||
                   (delivery != FS_RESUME_COMPLETED && delivery != FS_RESUME_CANCELLED &&
                    delivery != FS_RESUME_FAILED)) return -1;
        return frame->entry(frame->slots, frame->pc, 0); /* typed lanes, not a Join Bool */
    }
    switch (delivery) {
    case FS_RESUME_START:
        if (frame->pc != 0 || frame->targets != WANG_RESUME_PRODUCED_DEADLINE) return -1;
        return frame->entry(frame->slots, 0, 0);
    case FS_RESUME_COMPLETED:
    case FS_RESUME_CANCELLED:
    case FS_RESUME_FAILED:
    case FS_RESUME_CYCLE:
        if (frame->pc < 1 || frame->pc > frame->sites) return -1;
        return frame->entry(frame->slots, frame->pc, delivery == FS_RESUME_COMPLETED);
    default:
        return -1; /* dormant, duplicate or unknown delivery: never call the body */
    }
}

#if defined(WANG_PRIVATE_SERIAL_I32_V1)
#include "serial_i32_fs.inc"
#endif

static fs_dword fs_resume_tramp(fs_ptr raw) {
    FsResume *frame = (FsResume *)raw;
    FsTaskRec *task = frame->task;
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    if (task->serial) return fs_serial_worker(frame);
#endif
    int tls = TlsSetValue(fs_task_tls, (fs_ptr)task);
    int start = frame->pc == 0 && fs_produces_deadline(frame->targets);
    int typed = frame->targets == WANG_RESUME_PRODUCED_I32;
    int launch = typed && frame->pc == 0;
    int producer = typed && frame->pc == -1;
    /* The worker owns its frame exclusively until rearm. Keep only the
     * previously committed scalar epoch on this worker's stack. */
    unsigned writer = frame->pc == 2 && fs_unit_counted(frame->targets, frame->sites, frame->edges)
        ? fs_counted_writer(frame->targets) : 0;
    unsigned previous_budget = writer ? frame->remaining : 0;
    fs_i64 previous_sum = writer ? frame->slots[writer] : 0;
    fs_i64 previous_index = writer ? frame->slots[WANG_RESUME_CAPTURES] : 0;
    fs_i64 action = tls ? fs_resume_invoke(frame) : 0;
    /* The prologue does not yield an arbitrary Task handle. An action in
     * [1, 2^32] transports exactly one signed int32 duration to the existing
     * deadline service while this worker has the continuation's scope TLS. */
    int duration_ok = action > 0 && (fs_u64)action <= 0x100000000ull;
    fs_i64 produced = 0;
    if (start && duration_ok && !fs_task_should_stop()) {
        fs_i64 bits = action - 1;
        fs_i64 delay = bits > 0x7fffffffll ? bits - 0x100000000ll : bits;
        produced = fs_deadline_schedule(delay);
    }
    if (launch && action == 1) {
        produced = fs_start_i32_child(frame, frame->slots[WANG_RESUME_I32_VALUE]);
    }
    if (tls) TlsSetValue(fs_task_tls, (fs_ptr)0);
    FsResume *ready = 0;
    fs_heap_enter();
    CloseHandle(task->thread);
    task->thread = 0;
    int cancelled = fs_task_cancel_requested(task);
    if (producer && action == 1 && !cancelled && !task->body_failed) {
        fs_i64 value = frame->slots[WANG_RESUME_I32_VALUE];
        if (value < -2147483648ll || value > 2147483647ll) task->body_failed = 1;
        else {
            task->i32_value = (fs_i32)value;
            task->i32_staged = 1; /* not observable until fs_task_finish */
        }
    }
    if ((frame->targets & WANG_RESUME_UNIT_FLAG) && frame->edges == WANG_UNIT_RANGE_EDGES &&
        (cancelled || task->body_failed)) action = 0; /* no budget or new wait */
    int can_park = (start || launch) ? produced != 0
        : !typed && wang_resume_can_park(frame->edges, frame->sites, frame->pc, action, &frame->remaining);
    int suspended = can_park && !cancelled && !task->body_failed;
    int refused = 0;
    if (suspended) {
        frame->pc = (start || launch) ? 1 : action;
        if (start) frame->slots[WANG_RESUME_DEADLINE_SLOT] = produced;
        int armed = fs_resume_arm(frame, &ready);
        suspended = armed > 0;
        refused = armed < 0;
    }
    if (writer && !suspended) {
        /* A fault, late cancellation or refused transition must not
         * expose a partial update even to release-only cleanup. */
        frame->pc = 2;
        frame->remaining = previous_budget;
        frame->slots[writer] = previous_sum;
        frame->slots[WANG_RESUME_CAPTURES] = previous_index;
        frame->slots[WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS] = writer == 6 ? 7 : 15;
    }
    fs_heap_leave();
    if (!suspended) {
        int failed = start && frame->targets == WANG_RESUME_UNIT_DEADLINE ? !cancelled && !produced
            : start ? action != 0 && (!duration_ok || (!produced && !cancelled))
            : launch ? !cancelled && !produced
            : producer ? !cancelled && action != 1
            : action != 0 && !can_park;
        fs_resume_discard(frame, !tls || failed || refused, &ready);
    }
    fs_dispatch_resumes(ready);
    return 0;
}

static void fs_dispatch_resumes(FsResume *ready) {
    while (ready != 0) {
        FsResume *frame = ready;
        ready = frame->next;
        FsTaskRec *task = frame->task;
        fs_heap_enter();
        int cancelled = fs_task_cancel_requested(task);
        int unclaimed = fs_unit_alternating(frame->targets) && frame->delivery == FS_RESUME_WAITING;
        if (!cancelled && !unclaimed) {
            task->worker_id = fs_next_worker_id++;
            task->thread = CreateThread(0, 0, (fs_ptr)fs_resume_tramp, (fs_ptr)frame, 0, 0);
        }
        int started = task->thread != 0;
        fs_heap_leave();
        if (!started) fs_resume_discard(frame, !cancelled, &ready);
    }
}

#include "deadline_runtime_fs.inc"
#if defined(WANG_PRIVATE_LOCAL_IO_PROBE)
#include "local_io_fs.inc"
#endif

fs_i64 wang_task_after_ms(fs_i64 delay) {
    return fs_deadline_schedule(delay);
}

fs_i64 wang_task_deadline_failure_code(fs_i64 handle) {
    FsTaskRec *task = (FsTaskRec *)(fs_size_t)handle;
    if (task == 0) return 0;
    fs_heap_enter();
    fs_i64 result = task->done && task->terminal_failed ? task->deadline_reason : 0;
    fs_heap_leave();
    return result;
}

/* The caller holds the same heap gate used for parent links. Commit
 * before capacity admission: a Failed handle is still a registered child.
 * None of these transitions authorize an unrelated task or a later PC. */
static int fs_scope_bind(FsTaskRec *parent, FsResume *frame, int scoped, int leaf) {
    if (frame->targets == WANG_RESUME_UNIT_DEADLINE) {
        if (!scoped) return !parent;
        if (!parent || parent != fs_cur_task() || parent->scope_phase != FS_SCOPE_OPEN ||
            parent->detached || parent->tok || parent->parent || parent->body_finished ||
            !parent->thread || parent->children || !parent->ctx || fs_task_cancel_requested(parent)) return 0;
        FsScopeContext *ctx = (FsScopeContext *)parent->ctx;
        if (ctx->tag != FS_SCOPE_TAG || ctx->roles != FS_LOCAL_DEADLINE_ROLES ||
            ctx->seeded_entry != (fs_i64)(fs_size_t)frame->entry || ctx->child ||
            ctx->release_only || ctx->token || ctx->seed || ctx->sibling_entry) return 0;
        for (int i = 0; i < 3; ++i) if (frame->slots[i] != ctx->args[i]) return 0;
        /* The parent's context may retire before PC0. Retain only the
         * linked task edge and its authenticated activation phase. */
        frame->task->scope_phase = FS_LOCAL_DEADLINE_CHILD;
        ctx->child = (fs_i64)(fs_size_t)frame->task;
        parent->scope_phase = FS_SCOPE_BOUND;
        return 1;
    }
    if (frame->targets == WANG_UNIT_PARITY) return !scoped && !parent;
    if (frame->targets == WANG_UNIT_SCHEDULED) {
        if (!scoped) return !parent;
        if (!parent || fs_cur_task() != parent || parent->scope_phase != FS_SCOPE_OPEN ||
            parent->detached || parent->tok || parent->parent || parent->body_finished ||
            !parent->thread || parent->children || !parent->ctx || fs_task_cancel_requested(parent)) return 0;
        FsScopeContext *owner = (FsScopeContext *)parent->ctx;
        if (!fs_scheduled_inputs(owner) || owner->seeded_entry != (fs_i64)(fs_size_t)frame->entry) return 0;
        for (int i = 0; i < 4; ++i) if (frame->slots[i] != owner->args[i]) return 0;
        /* No publication channel. Registration itself consumes this permit,
         * including a real child that fails the following capacity check. */
        owner->child = (fs_i64)(fs_size_t)frame->task;
        parent->scope_phase = FS_SCOPE_SENT;
        return 1;
    }
    if (!scoped) return !parent || parent->scope_phase == FS_SCOPE_NONE;
    if (!parent || parent->detached || parent->body_finished || fs_task_cancel_requested(parent)) return 0;
    fs_i64 *slots = frame->slots;
    if (leaf) {
        FsResume *active = parent->active_drain;
        int branch = parent->scope_phase == FS_BRANCH_WAIT;
        if ((!branch && parent->scope_phase != FS_DRAIN_WAIT) || !active || active->task != parent ||
            active->pc != 1 || active->targets != WANG_RESUME_UNIT_DRAIN ||
            active->slots[1] != slots[0] || active->delegated_leaf) return 0;
        active->delegated_leaf = (fs_i64)(fs_size_t)frame->task;
        frame->task->scope_phase = FS_DRAIN_LEAF;
        parent->scope_phase = branch ? FS_BRANCH_BOUND : FS_DRAIN_BOUND;
        return 1;
    }
    if (!parent->ctx || (parent->scope_phase != FS_SCOPE_OPEN &&
        parent->scope_phase != FS_SEED_TAKEN && parent->scope_phase != FS_SELF_ACCEPTED)) return 0;
    FsScopeContext *ctx = (FsScopeContext *)parent->ctx;
    if (ctx->roles == FS_LOCAL_DEADLINE_ROLES) return 0;
    if (ctx->roles == FS_SELECT_ROLES) {
        if (parent->scope_phase != FS_SEED_TAKEN || frame->sites != 4 ||
            (fs_i64)(fs_size_t)frame->entry != ctx->seeded_entry ||
            frame->targets != WANG_UNIT_SELECT_OWNER || frame->edges != WANG_UNIT_SELECT_EDGES ||
            slots[0] != ctx->args[0] || slots[1] != ctx->args[1] ||
            slots[2] != ctx->seed || slots[3] != ctx->args[3]) return 0;
        frame->task->scope_phase = FS_SELECT_CHILD;
        ctx->child = (fs_i64)(fs_size_t)frame->task;
        parent->scope_phase = FS_SCOPE_BOUND;
        return 1;
    }
    if (frame->sites == 4) return 0;
    if (parent->scope_phase == FS_SELF_ACCEPTED) {
        if (ctx->roles != FS_ANCESTOR_ROLES || frame->targets != WANG_RESUME_UNIT_DRAIN ||
            ctx->args[0] != slots[0] || (fs_i64)(fs_size_t)parent != slots[1] ||
            ctx->args[3] != slots[2]) return 0;
        frame->task->scope_phase = FS_ANCESTOR_CHILD;
        ctx->child = (fs_i64)(fs_size_t)frame->task;
        parent->scope_phase = FS_SCOPE_BOUND;
        return 1;
    }
    if (parent->scope_phase != FS_SCOPE_OPEN || ctx->roles == FS_ANCESTOR_ROLES) return 0;
    if (ctx->roles == FS_PAIR_ROLES) {
        if (frame->targets != WANG_RESUME_UNIT_DRAIN || slots[2] ||
            ctx->args[0] != slots[0] || ctx->args[1] != slots[1]) return 0;
        frame->task->scope_phase = FS_BRANCH_WAIT;
        ctx->child = (fs_i64)(fs_size_t)frame->task;
        parent->scope_phase = FS_SCOPE_BOUND;
        return 1;
    }
    if (ctx->roles == FS_DRAIN_ROLES) {
        if (frame->targets != WANG_RESUME_UNIT_DRAIN ||
            ctx->args[0] != slots[0] || ctx->args[1] != slots[1] || ctx->args[2] != slots[2]) return 0;
        /* The resumed parent now owns the sole publication obligation.
         * The synchronous callback can return and free its descriptor. */
        frame->task->scope_phase = FS_DRAIN_WAIT;
        parent->scope_phase = FS_SCOPE_SENT;
        return 1;
    }
    if (frame->targets != WANG_RESUME_CAPTURED_UNIT ||
        fs_scope_role(ctx, FS_ROLE_TARGET) != slots[0] ||
        fs_scope_role(ctx, FS_ROLE_OWNER) != (slots[2] ? slots[1] : 0) ||
        fs_scope_role(ctx, FS_ROLE_EFFECTS) != (slots[2] ? slots[2] : slots[1])) return 0;
    ctx->child = (fs_i64)(fs_size_t)frame->task;
    parent->scope_phase = FS_SCOPE_BOUND;
    return 1;
}

fs_i64 wang_task_spawn_resumable(fs_i64 entry, fs_i64 sites, fs_i64 targets, fs_i64 edges,
                                  fs_i64 a0, fs_i64 a1, fs_i64 a2, fs_i64 a3) {
    int typed = (fs_u64)targets == WANG_RESUME_PRODUCED_I32;
    if (typed && (!entry || a2 || a3 || a0 < -2147483648ll || a0 > 2147483647ll)) return 0;
    fs_u64 layout = (fs_u64)targets;
    int scoped = (layout & WANG_UNIT_SCOPED_CHILD) != 0;
    if (layout == (WANG_RESUME_UNIT_DEADLINE | WANG_UNIT_SCOPED_CHILD)) {
        /* Keep the owner requirement for fs_scope_bind, not in the frame. */
        layout = WANG_RESUME_UNIT_DEADLINE;
        targets = (fs_i64)layout;
    }
    int local = layout == WANG_RESUME_UNIT_DEADLINE;
    if (local && (!entry || a0 != (fs_i32)a0 || !a1 || !a2 || a1 == a2 || a3)) return 0;
    int starts = fs_produces_deadline(layout) || typed;
    int leaf = 0;
    /* Test before removing the scope bit. A nested leaf cannot become
     * an external wait just by carrying the same one-slot selector. */
    int external_timer = sites == 1 && !edges &&
        layout == (WANG_RESUME_CAPTURED_UNIT | WANG_UNIT_EXTRA_MASK);
    if (scoped && sites == 3) {
        layout &= ~WANG_UNIT_SCOPED_CHILD;
        if (layout != (WANG_UNIT_SCHEDULED | (2ull << WANG_UNIT_EXTRA_SHIFT)) ||
            (fs_u64)edges != WANG_UNIT_RANGE_EDGES) return 0;
    } else if (scoped && sites == 4) {
        layout &= ~WANG_UNIT_SCOPED_CHILD;
        if (layout != (WANG_UNIT_SELECT_OWNER | (2ull << WANG_UNIT_EXTRA_SHIFT)) ||
            (fs_u64)edges != WANG_UNIT_SELECT_EDGES || !a1 || !a2 || !a3) return 0;
    } else if (scoped && !local) {
        if (sites != 1 || edges != 0 || a3) return 0;
        layout &= ~WANG_UNIT_SCOPED_CHILD;
        leaf = layout == (WANG_RESUME_CAPTURED_UNIT | WANG_UNIT_EXTRA_MASK);
        if (leaf) {
            if (a1 || a2) return 0;
        } else if (layout == WANG_RESUME_UNIT_DRAIN) {
            if (!a1 || a2) return 0; /* branch: no announcement capture */
        } else if (layout == (WANG_RESUME_UNIT_DRAIN | (1ull << WANG_UNIT_EXTRA_SHIFT))) {
            if (!a1 || !a2) return 0;
        } else {
            fs_u64 expected = WANG_RESUME_CAPTURED_UNIT;
            if (a2) expected |= 1ull << WANG_UNIT_EXTRA_SHIFT;
            if (layout != expected) return 0;
        }
    }
    if (!local && (layout & WANG_RESUME_UNIT_FLAG)) {
        unsigned extra = (unsigned)((layout & WANG_UNIT_EXTRA_MASK) >> WANG_UNIT_EXTRA_SHIFT);
        int owner = (layout & WANG_UNIT_SLOT2_ARC) != 0;
        fs_u64 route = layout & ~WANG_UNIT_ADMISSION_BITS;
        if (!fs_unit_route(route, sites, (fs_u64)edges) || !entry || !a0) return 0;
        if (!scoped && route == WANG_RESUME_UNIT_DRAIN) return 0;
        if ((sites == 8 && route == WANG_RESUME_CAPTURED_UNIT) || leaf || external_timer) {
            /* Same selector word as the single wait, but no second handle.
             * Never interpret the reserved code as three extra captures. */
            if (extra != 3 || owner || a1 || a2 || a3) return 0;
        } else if (!a1 || extra > 2 || (!extra && a2) || (extra < 2 && a3) ||
                   (owner && (!extra || !a2))) return 0;
        int counted = fs_unit_counted(route, sites, (fs_u64)edges);
        if (route == WANG_UNIT_SCHEDULED &&
            (a0 == a1 || a0 == a2 || a0 == a3 || a1 == a3 || a2 == a3)) return 0;
        if (counted && fs_counted_writer(route) == 6 && !fs_unit_alternating(route)) {
            if (extra != 1 || owner || !a2 || a3) return 0;
        } else if (sites == 4 || counted || fs_unit_graph(route, sites, (fs_u64)edges)) {
            /* Width four in these variants. Bit 43 would incorrectly
             * turn the captured Task at slot two into an Arc. */
            if (extra != 2 || owner || !a2 || !a3) return 0;
        } else if (sites == 3) {
            /* Task, Task, Task, Channel or Task, Task, Arc, bool. In the
             * latter PC3 reuses the first Task, not the retained Arc.
             * The same registry check below authenticates every Task. */
            if (extra != 2 || !a2) return 0;
            if (route == WANG_RESUME_UNIT_CHAIN) {
                if (owner || !a3) return 0;
            } else if (!owner || (fs_u64)a3 > 1u) return 0;
        } else if (route == WANG_RESUME_UNIT_PAIR) {
            /* Task, Task, Channel[, Arc] or Task, Task, Arc, scalar.
             * Both Task slots are authenticated by the normal registry below. */
            if (!a2 || (owner && extra != 2) || (!owner && extra == 2 && !a3)) return 0;
        }
        /* Consume only admission metadata. Retain the exact certified
         * target selectors across every subsequent registration. */
        targets = (fs_i64)route;
        layout = route & ~WANG_RESUME_UNIT_FLAG;
        if (counted) layout &= ~(WANG_UNIT_GUARDED_BREAK | WANG_UNIT_WRITER_MASK);
    }
    if (starts ? sites != 1 || edges != 0
        : !wang_resume_valid_plan(sites, layout, (fs_u64)edges)
          || !wang_resume_distinct(layout, a0, a1, a2, a3)) return 0;
    FsTaskRec *task = (FsTaskRec *)wang_rt_alloc(sizeof(FsTaskRec));
    if (task == 0) return 0;
    FsResume *frame = (FsResume *)wang_rt_alloc(sizeof(FsResume));
    if (frame == 0) {
        wang_rt_free(task);
        return 0;
    }
    /* Arena allocation is not assumed to be zero initialized. */
    wang_memset(task, 0, sizeof(*task));
    task->fallible = 1;
    frame->task = task;
    frame->entry = (fs_resume_entry)(fs_size_t)entry;
    wang_memset(frame->slots, 0, sizeof(frame->slots));
    frame->pc = starts ? 0 : 1;
    frame->delivery = starts ? FS_RESUME_START : FS_RESUME_WAITING;
    frame->observed_i32 = 0;
    frame->delegated_leaf = 0;
    frame->slots[0] = a0;
    frame->slots[1] = a1;
    frame->slots[2] = a2;
    frame->slots[3] = a3;
    frame->next = 0;
    frame->admitted = 0;

    fs_heap_enter();
    if (local) {
        int valid = scoped == (fs_cur_task() != 0);
        for (FsTaskRec *known = fs_task_registry; valid && known; known = known->registry_next) {
            fs_i64 handle = (fs_i64)(fs_size_t)known;
            if (handle == a1 || handle == a2) valid = 0;
        }
        if (!valid) {
            fs_heap_leave();
            wang_rt_free(frame);
            wang_rt_free(task);
            return 0;
        }
    }
    unsigned mask = WANG_RESUME_TASK_MASK((fs_u32)targets);
    for (unsigned slot = 0; slot < WANG_RESUME_CAPTURES; ++slot) {
        if (!(mask & (1u << slot))) continue;
        FsTaskRec *target = fs_task_registry;
        while (target != 0 && target != (FsTaskRec *)(fs_size_t)frame->slots[slot]) target = target->registry_next;
        if (!target || (external_timer &&
            (!target->root_deadline || target->unit_observed || fs_cur_task()))) {
            fs_heap_leave();
            wang_rt_free(frame);
            wang_rt_free(task);
            return 0; /* ownership has not transferred */
        }
    }
    if ((a3 && !fs_unit_alternating((fs_u64)targets) &&
         fs_unit_counted((fs_u64)targets, sites, (fs_u64)edges)) ||
        (sites == 4 && (fs_u64)targets == WANG_UNIT_SELECT_OWNER) ||
        (sites == 8 && ((fs_u64)targets == WANG_UNIT_GRAPH_OWNER ||
                        (fs_u64)targets == WANG_UNIT_NESTED_OWNER))) {
        /* The checker proves a retained Arc<int> or scoped channel. Reject a registered
         * Task substituted for it without dereferencing the offered word
         * as an owner. No reference has transferred on this failure. */
        for (FsTaskRec *known = fs_task_registry; known; known = known->registry_next) {
            if ((fs_i64)(fs_size_t)known != a3) continue;
            fs_heap_leave();
            wang_rt_free(frame);
            wang_rt_free(task);
            return 0;
        }
    }
    frame->sites = (fs_u32)sites;
    frame->targets = (fs_u64)targets;
    frame->edges = (fs_u64)edges;
    unsigned trips = (unsigned)WANG_RESUME_TRIPS((fs_u32)targets);
    frame->remaining = trips == 0 ? 0 : trips - 1;
    FsTaskRec *parent = fs_cur_task();
    if (!fs_scope_bind(parent, frame, scoped, leaf)) {
        fs_heap_leave();
        wang_rt_free(frame);
        wang_rt_free(task);
        return 0;
    }
    if (parent != 0 && !parent->detached) {
        task->parent = parent;
        ++parent->children;
    }
    /* Commit only after registry and owner checks. A real capacity-failed
     * observer consumes its edge too, without changing the timer itself. */
    if (external_timer) ((FsTaskRec *)(fs_size_t)a0)->unit_observed = 1;
    task->registry_next = fs_task_registry;
    fs_task_registry = task;
    /* An already-failed root deadline may be the first Task and may have
     * failed TLS allocation itself. Never dispatch without a valid slot. */
    int needs_tls = starts || external_timer;
    if (needs_tls && fs_task_tls == 0xffffffffu) fs_task_tls = TlsAlloc();
    if (fs_live_resume >= WANG_MAX_RESUMABLE_TASKS || (needs_tls && fs_task_tls == 0xffffffffu)) {
        fs_heap_leave();
        FsResume *ready = 0;
        fs_resume_discard(frame, 1, &ready);
        fs_dispatch_resumes(ready);
        return (fs_i64)(fs_size_t)task;
    }
    /* Existing captured awaits already have a shared TLS slot. A produced
     * deadline can instead be the very first ready Task in this process. */
    frame->admitted = 1;
    ++fs_live_resume;
    ++fs_pending_workers;
    FsResume *ready = 0;
    int armed = 1;
    if (starts) ready = frame;
    else armed = fs_resume_arm(frame, &ready);
    fs_heap_leave();
    if (armed <= 0) fs_resume_discard(frame, armed < 0, &ready);
    fs_dispatch_resumes(ready);
    return (fs_i64)(fs_size_t)task;
}

fs_i64 wang_task_cancel(fs_i64 h) {
    FsTaskRec *t = (FsTaskRec *)(fs_size_t)h;
    if (t == 0) {
        return 0;
    }
    fs_heap_enter();
    int accepted = !t->done && !fs_task_cancel_requested(t);
    FsResume *discard = 0;
    if (accepted) {
        t->requested = 1;
        discard = fs_resume_collect_cancelled();
    }
    fs_heap_leave();
    fs_resume_discard_batch(discard);
    return accepted;
}

fs_i64 wang_task_join(fs_i64 h) {
    FsTaskRec *t = (FsTaskRec *)(fs_size_t)h;
    if (t == 0) {
        return 0;
    }
    fs_heap_enter();
    for (FsTaskRec *caller = fs_cur_task(); caller != 0; caller = caller->parent) {
        if (caller == t) {
            fs_heap_leave();
            return 0; /* this waiter is itself part of the target */
        }
    }
    fs_heap_leave();
    /* The trampoline owns the OS handle; multiple joiners only read state. */
    for (;;) {
        fs_heap_enter();
        int done = t->done;
        int ok = !t->terminal_cancelled && !t->terminal_failed;
        fs_heap_leave();
        if (done) return ok;
        if (fs_task_should_stop()) return 0;
        Sleep(1);
    }
}

fs_i64 wang_task_done(fs_i64 h) {
    FsTaskRec *t = (FsTaskRec *)(fs_size_t)h;
    if (t == 0) return 0;
    fs_heap_enter();
    int done = t->done;
    fs_heap_leave();
    return done;
}

fs_i64 wang_task_completed(fs_i64 h) {
    FsTaskRec *t = (FsTaskRec *)(fs_size_t)h;
    if (t == 0) return 0;
    fs_heap_enter();
    int completed = t->done && !t->terminal_cancelled && !t->terminal_failed;
    fs_heap_leave();
    return completed;
}

fs_i64 wang_task_cancelled(fs_i64 h) {
    FsTaskRec *t = (FsTaskRec *)(fs_size_t)h;
    if (t == 0) {
        return 0;
    }
    fs_heap_enter();
    int cancelled = t->done ? t->terminal_cancelled : fs_task_cancel_requested(t);
    fs_heap_leave();
    return cancelled;
}

fs_i64 wang_task_failed(fs_i64 h) {
    FsTaskRec *t = (FsTaskRec *)(fs_size_t)h;
    if (t == 0) return 0;
    fs_heap_enter();
    int failed = t->done && t->terminal_failed;
    fs_heap_leave();
    return failed;
}

fs_i64 wang_task_failure_pending(void) {
    FsTaskRec *t = fs_cur_task();
    if (t == 0) return 0;
    fs_heap_enter();
    int failed = t->body_failed;
    fs_heap_leave();
    return failed;
}

fs_i64 wang_task_record_panic(const char *ptr, fs_i64 len) {
    FsTaskRec *t = fs_cur_task();
    if (t == 0 || !t->fallible) return 0;
    fs_heap_enter();
    int first = !t->body_failed;
    t->body_failed = 1;
    fs_heap_leave();
    if (first) {
        fs_write_to(FS_STD_ERROR, "wang: task panic: ", 18);
        fs_write_to(FS_STD_ERROR, ptr, (fs_size_t)len);
        fs_write_to(FS_STD_ERROR, "\n", 1);
    }
    return 1;
}

static fs_dword fs_task_tramp(fs_ptr raw) {
    FsTaskRec *t = (FsTaskRec *)raw;
    int tls = fs_task_tls != 0xFFFFFFFFu && TlsSetValue(fs_task_tls, (fs_ptr)t);
    int sibling = t->scope_phase == FS_PAIR_SIBLING;
    int dependency = t->scope_phase == FS_PAIR_TARGET;
    FsScopeContext *scope = t->scope_phase == FS_SCOPE_OPEN ? (FsScopeContext *)t->ctx : 0;
    int scheduled = scope && scope->roles == FS_SCHEDULED_ROLES;
    if ((scheduled || (scope && scope->roles == FS_LOCAL_DEADLINE_ROLES)) && tls && fs_cur_task() != t) tls = 0;
    if ((!scope && !sibling && !dependency) || tls) t->entry(t->ctx);
    else if (dependency) wang_channel_close(((FsScopeContext *)t->ctx)->args[0]);
    else if (scope && fs_scope_role(scope, FS_ROLE_OWNER)) {
        scope->release_only = 1;
        t->entry(scope); /* certified generated drop arm, never the parent body */
    }
    /* Both certified bodies end at their unique gate Receive. Only the
     * root's abort edge can close this channel, and never after Send.
     * Do not change ordinary Receive semantics or reinterpret cancellation. */
    int aborted = 0;
    if (sibling || dependency) {
        fs_i64 gate = sibling ? ((fs_i64 *)t->ctx)[1] : ((FsScopeContext *)t->ctx)->args[1];
        aborted = !tls || fs_cur_task() != t || (wang_channel_closed(gate) && !wang_channel_len(gate));
    }
    if (fs_task_tls != 0xFFFFFFFFu) TlsSetValue(fs_task_tls, (fs_ptr)0);
    int unpublished = scope && t->scope_phase != FS_SCOPE_SENT;
    if (unpublished && !scheduled) {
        if (scope->roles == FS_ANCESTOR_ROLES) wang_channel_close(scope->args[1]);
        if (scope->roles == FS_SELECT_ROLES) wang_channel_close(scope->args[3]);
        /* A root Receive must never wait for a parent that failed to enter,
         * returned before Send or lost its right to publish. Never cancel
         * the external dependency or close the effects channel. */
        if (t->scope_phase == FS_SCOPE_BOUND || t->scope_phase == FS_PAIR_BOUND)
            wang_task_cancel(scope->child); /* never retract a committed observation */
        wang_channel_close(fs_scope_role(scope, FS_ROLE_HANDOFF));
    }
    FsResume *ready = 0;
    fs_heap_enter();
    if (scope || sibling || dependency) {
        if ((aborted && !fs_task_cancel_requested(t)) ||
            (unpublished && ((!scheduled && !tls) || !fs_task_cancel_requested(t)))) t->body_failed = 1;
        fs_free_unlocked(t->ctx);
        t->ctx = 0;
        t->scope_phase = FS_SCOPE_NONE;
    }
    CloseHandle(t->thread);
    t->thread = 0;
    fs_task_finish(t, &ready);
    if (t->detached) {
        wang_rt_free(t->ctx);
        wang_rt_free(t);
    }
    --fs_pending_workers;
    fs_heap_leave();
    fs_dispatch_resumes(ready);
    return 0;
}

/* A token is a single 64-bit flag on the shared arena: 0 = live, 1 = cancelled.
 * Every task launched with it polls the flag at its blocking safe points. */
fs_i64 wang_token_new(void) {
    fs_i64 *flag = (fs_i64 *)wang_rt_alloc(sizeof(fs_i64));
    if (flag == 0) {
        return 0;
    }
    *flag = 0;
    return (fs_i64)(fs_size_t)flag;
}

fs_i64 wang_token_cancel(fs_i64 h) {
    if (h == 0) {
        return 0;
    }
    fs_heap_enter();
    fs_i64 *flag = (fs_i64 *)(fs_size_t)h;
    int accepted = *flag == 0;
    *flag = 1;
    FsResume *discard = accepted ? fs_resume_collect_cancelled() : 0;
    fs_heap_leave();
    fs_resume_discard_batch(discard);
    return accepted;
}

fs_i64 wang_token_cancelled(fs_i64 h) {
    if (h == 0) {
        return 0;
    }
    fs_heap_enter();
    int cancelled = *(fs_i64 *)(fs_size_t)h != 0;
    fs_heap_leave();
    return cancelled;
}

fs_i64 wang_token_check(fs_i64 h) {
    if (h == 0) {
        return 0;
    }
    fs_heap_enter();
    int cancelled = *(fs_i64 *)(fs_size_t)h != 0;
    FsTaskRec *t = fs_cur_task();
    FsResume *discard = 0;
    if (cancelled && t != 0 && !t->requested) {
        t->requested = 1;
        discard = fs_resume_collect_cancelled();
    }
    fs_heap_leave();
    fs_resume_discard_batch(discard);
    return cancelled;
}

fs_i64 wang_cancel_check(void) {
    FsTaskRec *t = fs_cur_task();
    if (t == 0) {
        return 0;
    }
    return fs_task_should_stop() ? 1 : 0;
}
/* Real wall clock and sleep. These used to be no-op stubs, so every AOT
 * program that timed its own work printed `ms=0` and every `time.sleep_ms`
 * returned immediately. GetSystemTimeAsFileTime is a VDSO-fast kernel32 call
 * and needs no CRT import. */
void wang_sleep_ms(fs_i64 ms) {
    while (ms > 0) {
        fs_i64 step = ms > 10 ? 10 : ms;
        Sleep((fs_dword)step);
        ms -= step;
        /* Cancellation safe point: the task ends itself here, which is what
         * the interpreter does at scheduler yield points. */
        if (fs_task_should_stop()) {
            return;
        }
    }
}

fs_i64 wang_now_ms(void) {
    unsigned int ft[2];
    GetSystemTimeAsFileTime(ft);
    fs_u64 v = ((fs_u64)ft[1] << 32) | (fs_u64)ft[0];
    return (fs_i64)(v / 10000ULL - 11644473600000ULL);
}

#include "clock_us.h"

/* Only linked into images that call Time.NowUs. Publish one process-local
 * first-read epoch without adding a scheduler/heap lock or startup work.
 * QPC's frequency is stable for the lifetime of the system. */
extern fs_i64 _InterlockedCompareExchange64(volatile fs_i64 *dst, fs_i64 value, fs_i64 expected);
#pragma intrinsic(_InterlockedCompareExchange64)
static volatile fs_i64 fs_clock_origin = -1;

static void fs_clock_unavailable(void) {
    static const char message[] = "wang: monotonic performance counter unavailable\n";
    fs_write_to(FS_STD_ERROR, message, sizeof(message) - 1);
    ExitProcess(1);
}

fs_i64 wang_now_us(void) {
    fs_i64 now, frequency;
    if (!QueryPerformanceFrequency(&frequency) || frequency <= 0 ||
        !QueryPerformanceCounter(&now) || now < 0) {
        fs_clock_unavailable();
        return 0;
    }

    fs_i64 origin = _InterlockedCompareExchange64(&fs_clock_origin, now, -1);
    if (origin == -1) return 0;
    /* A concurrent first reader can publish a sample newer than ours.
     * Resample against that epoch instead of subtracting a negative delta. */
    if (now < origin && !QueryPerformanceCounter(&now)) {
        fs_clock_unavailable();
        return 0;
    }
    if (now <= origin) return 0;
    return wang_qpc_elapsed_us((fs_u64)now - (fs_u64)origin, (fs_u64)frequency);
}

/* Test-harness state, mirroring the hosted runtime below. Inside a test the
 * failure is recorded and control returns to the wrapper (the native model has
 * no exceptions to unwind); standalone programs exit with status 1. */
static volatile int wang_test_active = 0;
static volatile int wang_test_failed = 0;
static char wang_test_msg[1024];

void wang_fail(const char *ptr, fs_size_t len) {
    if (wang_test_active) {
        /* Keep the first cause, even when a C helper reports twice. */
        if (wang_test_failed) return;
        fs_size_t n = len;
        if (n >= sizeof(wang_test_msg)) {
            n = sizeof(wang_test_msg) - 1;
        }
        if (ptr != 0 && n != 0) {
            wang_memcpy(wang_test_msg, ptr, n);
        }
        wang_test_msg[n] = '\0';
        wang_test_failed = 1;
        return;
    }
    fs_write_to(FS_STD_ERROR, "wang: ", 6);
    fs_write_to(FS_STD_ERROR, ptr, len);
    fs_write_to(FS_STD_ERROR, "\n", 1);
    ExitProcess(1);
}

/* Per-case wrapper called from the test harness main. Returns 0 when the
 * case passed, 1 when it recorded a failure -- the return type is fs_i32 to
 * match the I32 the Cranelift harness declares for `wang_test_run`.
 *
 * Output goes through the freestanding WriteFile helpers rather than stdio:
 * this object is compiled /Zl /DWANG_FREESTANDING with no C runtime, so the
 * hosted `printf` / `fprintf` paths below are not even in the image. The
 * split is deliberate and matches the hosted runtime: the diagnostic rides
 * stderr, the `test <name> ...` line rides stdout, which is what
 * `wang test --native` parses to count ok / FAILED. */
fs_i32 wang_test_run(const char *name, void (*fn)(void)) {
    fs_size_t nlen = wang_strlen(name);

    /* The generated harness opened this case before initializing globals. */
    if (!wang_test_failed) fn();
    wang_test_active = 0;

    if (wang_test_failed) {
        fs_size_t mlen = 0;
        while (wang_test_msg[mlen] != '\0' && mlen < sizeof(wang_test_msg)) {
            mlen++;
        }
        fs_write_to(FS_STD_ERROR, wang_test_msg, mlen);
        fs_write_to(FS_STD_ERROR, "\n", 1);
        fs_write("test ", 5);
        fs_write(name, nlen);
        fs_write(" ... FAILED\n", 12);
        return 1;
    }
    fs_write("test ", 5);
    fs_write(name, nlen);
    fs_write(" ... ok\n", 8);
    return 0;
}

/* crypto.hex_encode / crypto.hex_decode.
 *
 * These were stubs returning "", which is not merely "unsupported": an empty
 * result silently changes program behaviour. `csv.parse` strips a UTF-8 BOM
 * with `source.starts_with(crypto.hex_decode("efbbbf"))`, and
 * `starts_with("")` is always true, so every parse dropped its first
 * character. Real implementations, byte-for-byte identical to the hosted
 * pair below. */
static int fs_hex_nibble(int c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

WangStr *wang_hex_encode(const WangStr *s) {
    static const char digits[] = "0123456789abcdef";
    fs_size_t len = s == 0 ? 0 : s->len;
    WangStr *out = fs_str_alloc(len * 2u);
    if (out == 0) {
        return 0;
    }
    for (fs_size_t i = 0; i < len; i++) {
        unsigned char b = (unsigned char)s->data[i];
        out->data[2 * i] = digits[b >> 4];
        out->data[2 * i + 1] = digits[b & 15];
    }
    out->data[2 * len] = '\0';
    return out;
}

WangStr *wang_hex_decode(const WangStr *s) {
    fs_size_t len = s == 0 ? 0 : s->len;
    WangStr *out = fs_str_alloc(len / 2u);
    if (out == 0) {
        return 0;
    }
    fs_size_t n = 0;
    for (fs_size_t i = 0; i + 1 < len; i += 2) {
        int hi = fs_hex_nibble((unsigned char)s->data[i]);
        int lo = fs_hex_nibble((unsigned char)s->data[i + 1]);
        if (hi < 0 || lo < 0) {
            continue;
        }
        out->data[n++] = (char)((hi << 4) | lo);
    }
    out->len = n;
    out->data[n] = '\0';
    return out;
}

#include "plugin_windows.inc"

/* PE entry stub: call the generated `main` (argc, argv) and exit with its code. */
extern fs_i32 main(fs_i32, char **);
void mainCRTStartup(void) {
    fs_i32 code = main(0, (char **)0);
    char gate[8];
    if (GetEnvironmentVariableA("WANG_AOT_MEMSTATS", gate, sizeof(gate)) > 0 &&
        gate[0] == '1') {
        fs_report_memstats();
    }
    ExitProcess((fs_u32)code);
}

#else
static size_t rt_capacity_for(size_t need) {
    if (need < 8) {
        return 8;
    }
    size_t p = 8;
    while (p < need) {
        p *= 2;
    }
    return p;
}

static WangStr *wang_str_alloc_cap(size_t len, size_t cap) {
    WangStr *s = (WangStr *)malloc(sizeof(WangStr));
    if (s == NULL) {
        fputs("wang: out of memory\n", stderr);
        abort();
    }
    rt_record_alloc(sizeof(WangStr));
    s->data = (char *)malloc(cap + 1);
    if (s->data == NULL) {
        fputs("wang: out of memory\n", stderr);
        abort();
    }
    rt_record_alloc(cap + 1);
    s->len = len;
    s->cap = cap;
    s->data[len] = '\0';
    return s;
}

static WangStr *wang_str_alloc(size_t len) {
    return wang_str_alloc_cap(len, len);
}

/* The hosted backend owns the same two-block string layout as freestanding,
 * but must release both allocations with its own allocator. */
void wang_rt_free_str(void *ptr) {
    WangStr *s = (WangStr *)ptr;
    if (s == NULL) return;
    if (s->data != NULL) {
        rt_record_free(s->cap + 1);
        free(s->data);
    }
    rt_record_free(sizeof(WangStr));
    free(s);
}

WangStr *wang_str_new(const char *ptr, size_t len) {
    WangStr *s = wang_str_alloc(len);
    if (len != 0 && ptr != NULL) {
        memcpy(s->data, ptr, len);
    }
    return s;
}

/* Concatenation mirrors the freestanding lifecycle contract: the previous
 * binding passed as `a` is dead after this call. Append in place when spare
 * capacity exists; otherwise allocate a doubling-capacity string and release
 * the previous left operand. Bytes are copied out before freeing, so an
 * `a == b` self-alias cannot read freed memory. */
WangStr *wang_str_concat(const WangStr *a, const WangStr *b) {
    size_t alen = a == NULL ? 0 : a->len;
    size_t blen = b == NULL ? 0 : b->len;
    size_t need = alen + blen;
    if (a != NULL) {
        WangStr *ma = (WangStr *)a;
        if (ma->cap >= need) {
            if (blen != 0) {
                memcpy(ma->data + alen, b->data, blen);
            }
            ma->len = need;
            ma->data[need] = '\0';
            return ma;
        }
        WangStr *s = wang_str_alloc_cap(need, rt_capacity_for(need));
        if (alen != 0) {
            memcpy(s->data, a->data, alen);
        }
        if (blen != 0) {
            memcpy(s->data + alen, b->data, blen);
        }
        rt_record_free(a->len + 1);
        free(a->data);
        rt_record_free(sizeof(WangStr));
        free((void *)a);
        return s;
    }
    WangStr *s = wang_str_alloc_cap(need, rt_capacity_for(need));
    if (blen != 0) {
        memcpy(s->data, b->data, blen);
    }
    return s;
}

WangStr *wang_str_from_int(int64_t value) {
    char buf[32];
    int n = snprintf(buf, sizeof(buf), "%lld", (long long)value);
    return wang_str_new(buf, (size_t)(n < 0 ? 0 : n));
}

WangStr *wang_str_from_float(double value) {
    /* Same formatter as the freestanding lane, so every backend prints the
     * interpreter's shortest round-tripping decimal (never %.15g, which
     * truncates and spells Inf/NaN differently). */
    char buf[512];
    int n = rt_fmt_float(value, buf, (int)sizeof(buf));
    return wang_str_new(buf, (size_t)(n < 0 ? 0 : n));
}

WangStr *wang_str_from_bool(int64_t value) {
    return value != 0 ? wang_str_new("true", 4) : wang_str_new("false", 5);
}

static int wang_hex_nibble(int c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

WangStr *wang_hex_encode(const WangStr *s) {
    size_t len = s == NULL ? 0 : s->len;
    WangStr *out = wang_str_alloc(len * 2);
    static const char digits[] = "0123456789abcdef";
    for (size_t i = 0; i < len; i++) {
        unsigned char b = (unsigned char)s->data[i];
        out->data[2 * i] = digits[b >> 4];
        out->data[2 * i + 1] = digits[b & 15];
    }
    out->data[2 * len] = '\0';
    return out;
}

WangStr *wang_hex_decode(const WangStr *s) {
    size_t len = s == NULL ? 0 : s->len;
    size_t max = len / 2;
    WangStr *out = wang_str_alloc(max);
    size_t n = 0;
    for (size_t i = 0; i + 1 < len; i += 2) {
        int hi = wang_hex_nibble((unsigned char)s->data[i]);
        int lo = wang_hex_nibble((unsigned char)s->data[i + 1]);
        if (hi < 0 || lo < 0) continue;
        out->data[n++] = (char)((hi << 4) | lo);
    }
    out->len = n;
    out->data[n] = '\0';
    return out;
}

int64_t wang_str_eq(const WangStr *a, const WangStr *b) {
    size_t alen = a == NULL ? 0 : a->len;
    size_t blen = b == NULL ? 0 : b->len;
    if (alen != blen) {
        return 0;
    }
    if (alen == 0) {
        return 1;
    }
    return memcmp(a->data, b->data, alen) == 0 ? 1 : 0;
}

int64_t wang_str_cmp(const WangStr *a, const WangStr *b) {
    size_t alen = a == NULL ? 0 : a->len;
    size_t blen = b == NULL ? 0 : b->len;
    size_t common = alen < blen ? alen : blen;
    int cmp = common == 0 ? 0 : memcmp(a->data, b->data, common);
    if (cmp != 0) {
        return cmp < 0 ? -1 : 1;
    }
    if (alen == blen) {
        return 0;
    }
    return alen < blen ? -1 : 1;
}

void wang_print_str(const WangStr *s) {
    rt_set_std_binary();
    if (s != NULL && s->len != 0) {
        fwrite(s->data, 1, s->len, stdout);
    }
    fflush(stdout);
}

void wang_println_str(const WangStr *s) {
#if defined(_WIN32)
    _lock_file(stdout);
#else
    flockfile(stdout);
#endif
    wang_print_str(s);
    fputc('\n', stdout);
    fflush(stdout);
#if defined(_WIN32)
    _unlock_file(stdout);
#else
    funlockfile(stdout);
#endif
}

void wang_print_int(int64_t value) {
    printf("%lld", (long long)value);
    fflush(stdout);
}

void wang_println_int(int64_t value) {
    printf("%lld\n", (long long)value);
    fflush(stdout);
}

void wang_print_float(double value) {
    WangStr *s = wang_str_from_float(value);
    wang_print_str(s);
    wang_rt_free_str(s);
}

void wang_println_float(double value) {
    WangStr *s = wang_str_from_float(value);
    wang_println_str(s);
    wang_rt_free_str(s);
}

void wang_print_bool(int64_t value) {
    fputs(value != 0 ? "true" : "false", stdout);
    fflush(stdout);
}

void wang_println_bool(int64_t value) {
    fputs(value != 0 ? "true\n" : "false\n", stdout);
    fflush(stdout);
}

void wang_panic(const char *ptr, size_t len) {
    rt_set_std_binary();
    fputs("wang: ", stderr);
    if (ptr != NULL && len != 0) {
        fwrite(ptr, 1, len, stderr);
    }
    fputc('\n', stderr);
    fflush(stderr);
    abort();
}

static volatile int wang_test_active = 0;
static volatile int wang_test_failed = 0;
static char wang_test_msg[1024];

/* Assertion / panic failure entry from compiled Wang code. Inside a test
 * binary the diagnostic and failure flag are recorded; execution returns
 * normally to the harness wrapper (the native model has no exceptions to
 * unwind). Standalone programs exit with status 1.
 */
void wang_fail(const char *ptr, size_t len) {
    if (wang_test_active) {
        /* Keep the first cause, even when a C helper reports twice. */
        if (wang_test_failed) return;
        size_t n = len;
        if (n >= sizeof(wang_test_msg)) {
            n = sizeof(wang_test_msg) - 1;
        }
        if (ptr != NULL && n != 0) {
            memcpy(wang_test_msg, ptr, n);
        }
        wang_test_msg[n] = '\0';
        wang_test_failed = 1;
        return;
    }
    fputs("wang: ", stderr);
    if (ptr != NULL && len != 0) {
        fwrite(ptr, 1, len, stderr);
    }
    fputc('\n', stderr);
    fflush(stderr);
    exit(1);
}

/* Per-case wrapper called from the test harness main. Returns 0 when the
 * case passed, 1 when it recorded a failure.
 */
int wang_test_run(const char *name, void (*fn)(void)) {
    /* The generated harness opened this case before initializing globals. */
    if (!wang_test_failed) fn();
    wang_test_active = 0;
    if (wang_test_failed) {
        fprintf(stderr, "%s\n", wang_test_msg);
        fflush(stderr);
        printf("test %s ... FAILED\n", name);
        fflush(stdout);
        return 1;
    }
    printf("test %s ... ok\n", name);
    fflush(stdout);
    return 0;
}

#ifdef WANG_PLUGINS
#if defined(_WIN32)
#include <windows.h>
typedef unsigned int (*WangAbiVersionFn)(void);
typedef int (*WangRunFn)(const char *);
#else
#include <dlfcn.h>
#include <fcntl.h>
#include <limits.h>
#include <time.h>
#include <unistd.h>
typedef unsigned int (*WangAbiVersionFn)(void);
typedef int (*WangRunFn)(const char *);
#endif

#ifdef WANG_HOST_APPENDED
/* The CLI appends the matching host runtime to the AOT executable:
 * [host bytes][u64 little-endian length]["WANGHOST"]. Nothing is compiled
 * into the object, so the build cache stays small. The trailer is only read
 * when WANG_PLUGIN is set. */
#include <errno.h>
#if defined(__APPLE__)
#include <mach-o/dyld.h>
#endif

static uint64_t wang_host_le64(const unsigned char *p) {
    uint64_t value = 0;
    for (int i = 7; i >= 0; --i) {
        value = (value << 8) | (uint64_t)p[i];
    }
    return value;
}

static int wang_self_path(char *path, size_t cap) {
#if defined(_WIN32)
    DWORD n = GetModuleFileNameA(NULL, path, (DWORD)cap);
    return (n > 0 && (size_t)n < cap) ? 0 : -1;
#elif defined(__APPLE__)
    uint32_t size = (uint32_t)cap;
    return _NSGetExecutablePath(path, &size) == 0 ? 0 : -1;
#else
    ssize_t n = readlink("/proc/self/exe", path, cap - 1);
    if (n <= 0 || (size_t)n >= cap) {
        return -1;
    }
    path[n] = '\0';
    return 0;
#endif
}

static int wang_host_open(unsigned long long *length, FILE **source) {
    char self[4096];
    if (wang_self_path(self, sizeof(self)) != 0) {
        fprintf(stderr, "wang: cannot resolve the AOT executable: %s\n", strerror(errno));
        return -1;
    }
    FILE *file = fopen(self, "rb");
    if (file == NULL) {
        fprintf(stderr, "wang: cannot open %s: %s\n", self, strerror(errno));
        return -1;
    }
    unsigned char tail[16];
    if (fseek(file, -16L, SEEK_END) != 0 || fread(tail, 1, sizeof(tail), file) != sizeof(tail)) {
        fprintf(stderr, "wang: cannot read the AOT trailer from %s\n", self);
        fclose(file);
        return -1;
    }
    if (memcmp(tail + 8, "WANGHOST", 8) != 0) {
        fputs("wang: no appended plugin host trailer\n", stderr);
        fclose(file);
        return -1;
    }
    unsigned long long len = (unsigned long long)wang_host_le64(tail);
    if (len == 0 || len > 512ULL * 1024ULL * 1024ULL) {
        fprintf(stderr, "wang: invalid appended host length %llu\n", len);
        fclose(file);
        return -1;
    }
    if (fseek(file, -(long)(16 + len), SEEK_END) != 0) {
        fputs("wang: cannot seek to the appended plugin host\n", stderr);
        fclose(file);
        return -1;
    }
    *length = len;
    *source = file;
    return 0;
}

static int wang_host_copy(FILE *source, FILE *target, unsigned long long length) {
    unsigned char buffer[8192];
    unsigned long long left = length;
    while (left > 0) {
        size_t want = left < sizeof(buffer) ? (size_t)left : sizeof(buffer);
        size_t got = fread(buffer, 1, want, source);
        if (got != want || fwrite(buffer, 1, got, target) != got) {
            return -1;
        }
        left -= got;
    }
    return 0;
}

#if defined(_WIN32)
static int wang_host_extract(char *path, size_t cap) {
    unsigned long long length = 0;
    FILE *source = NULL;
    if (wang_host_open(&length, &source) != 0) {
        return -1;
    }
    char dir[MAX_PATH];
    DWORD used = GetTempPathA((DWORD)sizeof(dir), dir);
    if (used == 0 || used >= sizeof(dir) || GetTempFileNameA(dir, "wgh", 0, path) == 0) {
        fclose(source);
        return -1;
    }
    FILE *target = fopen(path, "wb");
    if (target == NULL) {
        fclose(source);
        DeleteFileA(path);
        return -1;
    }
    int failed = wang_host_copy(source, target, length) != 0;
    failed = fclose(target) != 0 || failed;
    fclose(source);
    if (failed) {
        DeleteFileA(path);
        return -1;
    }
    (void)cap;
    return 0;
}
#else
static int wang_host_extract(char *path, size_t cap) {
    unsigned long long length = 0;
    FILE *source = NULL;
    if (wang_host_open(&length, &source) != 0) {
        return -1;
    }
    const char *dir = getenv("TMPDIR");
    if (dir == NULL || *dir == '\0') {
        dir = "/tmp";
    }
#if defined(__APPLE__)
    const char *suffix = ".dylib";
#else
    const char *suffix = ".so";
#endif
    int fd = -1;
    for (unsigned int attempt = 0; attempt < 100; ++attempt) {
        int n = snprintf(
            path,
            cap,
            "%s/wang-host-%ld-%lu%s",
            dir,
            (long)getpid(),
            (unsigned long)time(NULL) + attempt,
            suffix);
        if (n < 0 || (size_t)n >= cap) {
            fputs("wang: plugin host path is too long\n", stderr);
            fclose(source);
            return -1;
        }
        fd = open(path, O_CREAT | O_EXCL | O_WRONLY, 0700);
        if (fd >= 0) {
            break;
        }
    }
    if (fd < 0) {
        fprintf(stderr, "wang: cannot create plugin host in %s: %s\n", dir, strerror(errno));
        fclose(source);
        return -1;
    }
    FILE *target = fdopen(fd, "wb");
    if (target == NULL) {
        fprintf(stderr, "wang: cannot open plugin host stream: %s\n", strerror(errno));
        close(fd);
        fclose(source);
        unlink(path);
        return -1;
    }
    int failed = wang_host_copy(source, target, length) != 0;
    failed = fclose(target) != 0 || failed;
    fclose(source);
    if (failed) {
        fprintf(stderr, "wang: cannot write plugin host %s: %s\n", path, strerror(errno));
        unlink(path);
        return -1;
    }
    return 0;
}
#endif
#endif

int wang_plugin_bootstrap(void) {
    const char *plugin = getenv("WANG_PLUGIN");
    if (plugin == NULL || *plugin == '\0') {
        return -1;
    }
    int once = getenv("WANG_PLUGIN_ONCE") != NULL;

#if defined(_WIN32)
#ifdef WANG_HOST_APPENDED
    char path[1024];
    if (wang_host_extract(path, sizeof(path)) != 0) {
        fputs("wang: cannot extract the appended plugin host\n", stderr);
        return 127;
    }
    HMODULE handle = LoadLibraryA(path);
    if (handle == NULL) {
        fprintf(stderr, "wang: cannot load the appended plugin host (error %lu)\n", (unsigned long)GetLastError());
        DeleteFileA(path);
        return 127;
    }
    (void)MoveFileExA(path, NULL, MOVEFILE_DELAY_UNTIL_REBOOT);
#else
    HMODULE handle = LoadLibraryA("wang_host.dll");
    if (handle == NULL) {
        fputs("wang: cannot load wang_host.dll next to the AOT binary\n", stderr);
        return 127;
    }
#endif
    WangAbiVersionFn version = (WangAbiVersionFn)(void *)GetProcAddress(handle, "wang_host_abi_version");
    if (version == NULL || version() != 1) {
        fputs("wang: wang_host.dll ABI mismatch\n", stderr);
        return 127;
    }
    WangRunFn run = (WangRunFn)(void *)GetProcAddress(handle, once ? "wang_host_run" : "wang_host_run_watch");
    if (run == NULL) {
        fputs("wang: wang_host.dll has no plugin entry point\n", stderr);
        return 127;
    }
    return run(plugin);
#else
#ifdef WANG_HOST_APPENDED
    char path[1024];
    if (wang_host_extract(path, sizeof(path)) != 0) {
        fputs("wang: cannot extract the appended plugin host\n", stderr);
        return 127;
    }
    void *handle = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (handle == NULL) {
        fprintf(stderr, "wang: cannot load the appended plugin host: %s\n", dlerror());
        unlink(path);
        return 127;
    }
    unlink(path);
#else
#if defined(__APPLE__)
    const char *library = "libwang_host.dylib";
#else
    const char *library = "libwang_host.so";
#endif
    void *handle = dlopen(library, RTLD_NOW | RTLD_LOCAL);
    if (handle == NULL) {
        fputs("wang: cannot load libwang_host next to the AOT binary\n", stderr);
        return 127;
    }
#endif
    WangAbiVersionFn version = (WangAbiVersionFn)dlsym(handle, "wang_host_abi_version");
    if (version == NULL || version() != 1) {
        fputs("wang: libwang_host ABI mismatch\n", stderr);
        return 127;
    }
    WangRunFn run = (WangRunFn)dlsym(handle, once ? "wang_host_run" : "wang_host_run_watch");
    if (run == NULL) {
        fputs("wang: libwang_host has no plugin entry point\n", stderr);
        return 127;
    }
    return run(plugin);
#endif
}
#endif

/* ---- Native channels, tasks and cooperative cancellation -----------------
 * These are AOT primitives: handles are pointers widened to int64_t. The
 * generated code calls them directly; no VM or interpreter is involved.
 */
#if defined(_WIN32)
typedef volatile LONG WCancelFlag;
static int w_cancel_get(WCancelFlag *flag) { return InterlockedCompareExchange(flag, 0, 0) != 0; }
static int w_cancel_set(WCancelFlag *flag) { return InterlockedExchange(flag, 1) == 0; }
#else
typedef _Atomic(int) WCancelFlag;
static int w_cancel_get(WCancelFlag *flag) { return *flag != 0; }
static int w_cancel_set(WCancelFlag *flag) { return atomic_exchange(flag, 1) == 0; }
#endif

typedef struct WToken {
    WCancelFlag flag;
} WToken;

#if defined(_WIN32)
typedef CRITICAL_SECTION WMutex;
typedef CONDITION_VARIABLE WCond;
static void w_mutex_init(WMutex *m) { InitializeCriticalSection(m); }
static void w_mutex_lock(WMutex *m) { EnterCriticalSection(m); }
static void w_mutex_unlock(WMutex *m) { LeaveCriticalSection(m); }
static void w_cond_init(WCond *c) { InitializeConditionVariable(c); }
static void w_cond_wait(WCond *c, WMutex *m, int ms) {
    SleepConditionVariableCS(c, m, (DWORD)ms);
}
static void w_cond_broadcast(WCond *c) { WakeAllConditionVariable(c); }
#else
typedef pthread_mutex_t WMutex;
typedef pthread_cond_t WCond;
static void w_mutex_init(WMutex *m) { pthread_mutex_init(m, NULL); }
static void w_mutex_lock(WMutex *m) { pthread_mutex_lock(m); }
static void w_mutex_unlock(WMutex *m) { pthread_mutex_unlock(m); }
static void w_cond_init(WCond *c) { pthread_cond_init(c, NULL); }
static void w_cond_wait(WCond *c, WMutex *m, int ms) {
    struct timespec ts;
    clock_gettime(CLOCK_REALTIME, &ts);
    ts.tv_sec += ms / 1000;
    ts.tv_nsec += (long)(ms % 1000) * 1000000L;
    if (ts.tv_nsec >= 1000000000L) {
        ts.tv_sec += 1;
        ts.tv_nsec -= 1000000000L;
    }
    pthread_cond_timedwait(c, m, &ts);
}
static void w_cond_broadcast(WCond *c) { pthread_cond_broadcast(c); }
#endif

typedef struct WChannel {
    WMutex mu;
    WCond cv;
    int64_t *data;
    size_t cap;
    size_t len;
    size_t head;
    int closed;
} WChannel;

typedef struct WResume WResume;
typedef struct WTask {
    int detached;
    WMutex mu;
    WCond cv;
    WToken *token;
    int done; /* protected by mu */
    int cancelled; /* protected by mu */
    WCancelFlag requested;
    struct WTask *parent;
    size_t children; /* protected by mu */
    int body_finished;
    int child_cancelled;
    int fallible;
    int body_failed;
    int child_failed;
    int failed;
    void (*entry)(void *);
    void *ctx;

    WResume *waiters;
    WResume *ready_resume;
    struct WTask *registry_next;
} WTask;

typedef struct WPoolNode {
    WTask *task;
    struct WPoolNode *next;
} WPoolNode;

struct WResume {
    WTask *task;
    WResume *next;
    WResume **target_link;
    WResume *next_dormant;
    WResume **dormant_link;
    WPoolNode node; /* intrusive node is reusable after its prior step dequeues */
    int64_t (*entry)(void *, int64_t, int64_t);
    int64_t slots[WANG_RESUME_FRAME_SLOTS]; /* captures, spills, initialized mask, next PC */
    uint64_t targets;
    uint32_t sites;
    uint64_t edges;
    unsigned remaining;
    int64_t pc;
    int64_t result;
    int admitted;
};

typedef struct WPool {
    int64_t pending;
    WMutex mu;
    WCond cv;
    WPoolNode *head;
    WPoolNode *tail;
    int idle;
    int threads;
    int queued;
    int resumable;
    WResume *dormant;
    WTask *registry;
} WPool;

static WPool wang_pool;
#define WANG_MAX_RESUMABLE_TASKS 256
static void wang_pool_init(void);
static void wang_dispatch_resumes(WResume *ready);
static void wang_resume_discard(WResume *frame, int failure, WResume **ready);
static void wang_resume_discard_batch(WResume *discard);

#if defined(_WIN32)
__declspec(thread) static WTask *wang_current_task = NULL;
__declspec(thread) static int64_t wang_worker_id = 1;
__declspec(thread) static int wang_cancel_pending = 0;
#else
static _Thread_local WTask *wang_current_task = NULL;
static _Thread_local int64_t wang_worker_id = 1;
static _Thread_local int wang_cancel_pending = 0;
#endif

int64_t wang_thread_id(void) { return wang_worker_id; }

static void wang_pool_grow_if_blocked(void);

static void wang_runtime_error(const char *message) {
    fprintf(stderr, "wang: runtime error: %s\n", message);
    fflush(stderr);
    abort();
}

double wang_bits_f64(int64_t bits) {
    double value;
    memcpy(&value, &bits, sizeof(value));
    return value;
}

int64_t wang_channel_create(int64_t capacity) {
    if (capacity < 1) capacity = 1;
    if (capacity > 1000000) capacity = 1000000;
    WChannel *ch = (WChannel *)calloc(1, sizeof(WChannel));
    if (ch == NULL) wang_runtime_error("out of memory creating channel");
    ch->cap = (size_t)capacity;
    ch->data = (int64_t *)calloc(ch->cap, sizeof(int64_t));
    if (ch->data == NULL) wang_runtime_error("out of memory creating channel buffer");
    w_mutex_init(&ch->mu);
    w_cond_init(&ch->cv);
    return (int64_t)(intptr_t)ch;
}

static WChannel *wang_channel(int64_t handle) {
    if (handle == 0) wang_runtime_error("invalid channel handle");
    return (WChannel *)(intptr_t)handle;
}

static int wang_task_cancel_requested(WTask *task) {
    for (; task != NULL; task = task->parent) {
        if (w_cancel_get(&task->requested) || (task->token != NULL && w_cancel_get(&task->token->flag))) return 1;
    }
    return 0;
}

/* Both lists are owned by the pool gate. Callbacks/Arc drops happen after all
 * task and pool locks are released, even for token-driven descendant wakes. */
static void wang_resume_unindex(WResume *frame) {
    *frame->dormant_link = frame->next_dormant;
    if (frame->next_dormant != NULL) frame->next_dormant->dormant_link = frame->dormant_link;
    frame->dormant_link = NULL;
    frame->target_link = NULL;
}

static WResume *wang_resume_collect_cancelled(void) {
    WResume *discard = NULL;
    for (WResume *frame = wang_pool.dormant; frame != NULL;) {
        WResume *next = frame->next_dormant;
        if (wang_task_cancel_requested(frame->task)) {
            *frame->target_link = frame->next;
            if (frame->next != NULL) frame->next->target_link = frame->target_link;
            wang_resume_unindex(frame);
            frame->next = discard;
            discard = frame;
        }
        frame = next;
    }
    return discard;
}

int64_t wang_cancel_check(void) {
    if (!wang_task_cancel_requested(wang_current_task)) return 0;
    wang_cancel_pending = 1;
    return 1;
}

int64_t wang_channel_send(int64_t handle, int64_t value) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    while (ch->len >= ch->cap) {
        if (ch->closed) {
            w_mutex_unlock(&ch->mu);
            wang_runtime_error("send on closed channel");
        }
        if (wang_cancel_check()) {
            w_mutex_unlock(&ch->mu);
            return 0;
        }
        wang_pool_grow_if_blocked();
        w_cond_wait(&ch->cv, &ch->mu, 5);
    }
    if (ch->closed) {
        w_mutex_unlock(&ch->mu);
        wang_runtime_error("send on closed channel");
    }
    size_t tail = (ch->head + ch->len) % ch->cap;
    ch->data[tail] = value;
    ch->len += 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return 1;
}

int64_t wang_channel_try_send(int64_t handle, int64_t value) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    if (ch->closed || ch->len >= ch->cap) {
        w_mutex_unlock(&ch->mu);
        return 0;
    }
    size_t tail = (ch->head + ch->len) % ch->cap;
    ch->data[tail] = value;
    ch->len += 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return 1;
}

int64_t wang_channel_receive(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    while (ch->len == 0) {
        if (ch->closed) {
            w_mutex_unlock(&ch->mu);
            wang_runtime_error("receive from closed channel");
        }
        if (wang_cancel_check()) {
            w_mutex_unlock(&ch->mu);
            return 0;
        }
        wang_pool_grow_if_blocked();
        w_cond_wait(&ch->cv, &ch->mu, 5);
    }
    int64_t value = ch->data[ch->head];
    ch->head = (ch->head + 1) % ch->cap;
    ch->len -= 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return value;
}

int64_t wang_channel_try_receive(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    if (ch->len == 0) {
        w_mutex_unlock(&ch->mu);
        return 0;
    }
    int64_t value = ch->data[ch->head];
    ch->head = (ch->head + 1) % ch->cap;
    ch->len -= 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return value;
}

int64_t wang_channel_receive_or(int64_t handle, int64_t fallback) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    if (ch->len == 0) {
        w_mutex_unlock(&ch->mu);
        return fallback;
    }
    int64_t value = ch->data[ch->head];
    ch->head = (ch->head + 1) % ch->cap;
    ch->len -= 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return value;
}

int64_t wang_channel_close(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    ch->closed = 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return 1;
}

int64_t wang_channel_closed(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    int closed = ch->closed;
    w_mutex_unlock(&ch->mu);
    return closed ? 1 : 0;
}

int64_t wang_channel_len(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    int64_t len = (int64_t)ch->len;
    w_mutex_unlock(&ch->mu);
    return len;
}

int64_t wang_channel_capacity(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    return (int64_t)ch->cap;
}

int64_t wang_token_new(void) {
    WToken *token = (WToken *)calloc(1, sizeof(WToken));
    if (token == NULL) wang_runtime_error("out of memory creating cancellation token");
    return (int64_t)(intptr_t)token;
}

static WToken *wang_token(int64_t handle) {
    if (handle == 0) wang_runtime_error("invalid cancellation token");
    return (WToken *)(intptr_t)handle;
}

int64_t wang_token_cancel(int64_t handle) {
    WToken *token = wang_token(handle);
    int accepted = w_cancel_set(&token->flag);
    if (accepted) {
        wang_pool_init();
        w_mutex_lock(&wang_pool.mu);
        WResume *discard = wang_resume_collect_cancelled();
        w_mutex_unlock(&wang_pool.mu);
        wang_resume_discard_batch(discard);
    }
    return accepted;
}

int64_t wang_token_cancelled(int64_t handle) {
    return w_cancel_get(&wang_token(handle)->flag);
}

int64_t wang_token_check(int64_t handle) {
    if (w_cancel_get(&wang_token(handle)->flag)) return wang_cancel_check();
    return 0;
}

static void wang_task_finish(WTask *task, WResume **ready) {
    int body = 1;
    int child_cancelled = 0;
    int child_failed = 0;
    while (task != NULL) {
        w_mutex_lock(&task->mu);
        if (body) {
            task->body_finished = 1;
        } else {
            task->children--;
            task->child_cancelled |= child_cancelled;
            task->child_failed |= child_failed;
        }
        if (!task->body_finished || task->children != 0) {
            w_mutex_unlock(&task->mu);
            return;
        }
        task->failed = task->body_failed || task->child_failed;
        task->cancelled = !task->failed && (task->child_cancelled || wang_task_cancel_requested(task));
        /* Lock order is task mutex then pool mutex, also used by Join, Cancel
         * and registration; a dispatched worker never runs under either. */
        w_mutex_lock(&wang_pool.mu);
        WResume *waiter = task->waiters;
        task->waiters = NULL;
        while (waiter != NULL) {
            WResume *next = waiter->next;
            wang_resume_unindex(waiter);
            waiter->result = !task->cancelled && !task->failed;
            waiter->next = *ready;
            *ready = waiter;
            waiter = next;
        }
        w_mutex_unlock(&wang_pool.mu);
        task->done = 1;
        child_cancelled = task->cancelled;
        child_failed = task->failed;
        w_cond_broadcast(&task->cv);
        w_mutex_unlock(&task->mu);
        task = task->parent;
        body = 0;
    }
}

/* Caller holds target mutex then pool gate. The old queue/park link has
 * already been claimed, so the same frame and lifetime ticket can re-arm. */
static WTask *wang_resume_target(WResume *frame, int64_t pc) {
    return (WTask *)(intptr_t)frame->slots[wang_resume_selected_slot(frame->targets, (unsigned)pc, frame->remaining)];
}

static void wang_resume_arm(WResume *frame, WResume **ready) {
    WTask *target = wang_resume_target(frame, frame->pc);
    int cycle = 0;
    for (WTask *scope = frame->task; scope != NULL; scope = scope->parent) {
        if (scope == target) { cycle = 1; break; }
    }
    if (cycle || target->done || wang_task_cancel_requested(frame->task)) {
        frame->result = !cycle && target->done && !target->cancelled && !target->failed;
        frame->next = *ready;
        *ready = frame;
    } else {
        frame->next = target->waiters;
        frame->target_link = &target->waiters;
        if (frame->next != NULL) frame->next->target_link = &frame->next;
        target->waiters = frame;
        frame->next_dormant = wang_pool.dormant;
        frame->dormant_link = &wang_pool.dormant;
        if (frame->next_dormant != NULL) frame->next_dormant->dormant_link = &frame->next_dormant;
        wang_pool.dormant = frame;
    }
}

/* Returns true for continuations whose single pending ticket is managed by
 * their final cleanup path, not the pool's per-ordinary-job epilogue. */
static int wang_task_run(WTask *task) {
    wang_current_task = task;
    wang_cancel_pending = 0;
    WResume *frame = task->ready_resume;
    task->ready_resume = NULL;
    int64_t action = 0;
    if (frame != NULL) {
        action = frame->entry(frame->slots, frame->pc, frame->result);
    } else {
        task->entry(task->ctx);
    }
    if (wang_cancel_pending) w_cancel_set(&task->requested);
    wang_current_task = NULL;
    wang_cancel_pending = 0;
    WResume *ready = NULL;
    if (frame != NULL) {
        int can_park = wang_resume_can_park(frame->edges, frame->sites, frame->pc, action, &frame->remaining);
        int suspended = 0;
        if (can_park) {
            WTask *target = wang_resume_target(frame, action);
            w_mutex_lock(&target->mu);
            w_mutex_lock(&wang_pool.mu);
            suspended = !wang_task_cancel_requested(task) && !task->body_failed;
            if (suspended) {
                frame->pc = action;
                wang_resume_arm(frame, &ready);
            }
            w_mutex_unlock(&wang_pool.mu);
            w_mutex_unlock(&target->mu);
        }
        if (!suspended) wang_resume_discard(frame, action != 0 && !can_park, &ready);
        wang_dispatch_resumes(ready);
        return 1;
    }
    wang_task_finish(task, &ready);
    wang_dispatch_resumes(ready);
    return 0;
}

#if defined(_WIN32)
static INIT_ONCE wang_pool_once = INIT_ONCE_STATIC_INIT;
static BOOL CALLBACK wang_pool_init_cb(PINIT_ONCE once, PVOID param, PVOID *context) {
    (void)once;
    (void)param;
    (void)context;
    w_mutex_init(&wang_pool.mu);
    w_cond_init(&wang_pool.cv);
    return TRUE;
}
static void wang_pool_init(void) {
    InitOnceExecuteOnce(&wang_pool_once, wang_pool_init_cb, NULL, NULL);
}
#else
static pthread_once_t wang_pool_once = PTHREAD_ONCE_INIT;
static void wang_pool_init_cb(void) {
    w_mutex_init(&wang_pool.mu);
    w_cond_init(&wang_pool.cv);
}
static void wang_pool_init(void) {
    pthread_once(&wang_pool_once, wang_pool_init_cb);
}
#endif

#if defined(_WIN32)
static DWORD WINAPI wang_pool_worker(LPVOID raw);
#else
static void *wang_pool_worker(void *raw);
#endif

void wang_task_drain(void) {
    wang_pool_init();
    w_mutex_lock(&wang_pool.mu);
    while (wang_pool.pending != 0)
        w_cond_wait(&wang_pool.cv, &wang_pool.mu, 1000);
    w_mutex_unlock(&wang_pool.mu);
}

static void wang_pool_run(WPoolNode *node) {
    WTask *task = node->task;
    if (task->ready_resume == NULL) free(node);
    if (wang_task_run(task)) return;
    if (task->detached) {
#if defined(_WIN32)
        DeleteCriticalSection(&task->mu);
#else
        pthread_cond_destroy(&task->cv);
        pthread_mutex_destroy(&task->mu);
#endif
        free(task->ctx);
        free(task->token);
        free(task);
    }
    w_mutex_lock(&wang_pool.mu);
    if (--wang_pool.pending == 0) w_cond_broadcast(&wang_pool.cv);
    w_mutex_unlock(&wang_pool.mu);
}

static void wang_pool_spawn_worker_locked(void) {
    if (wang_pool.threads >= 1024) return;
    wang_pool.threads += 1;
    void *id = (void *)(uintptr_t)(wang_pool.threads + 1);
#if defined(_WIN32)
    HANDLE thread = CreateThread(NULL, 0, wang_pool_worker, id, 0, NULL);
    if (thread == NULL) {
        wang_pool.threads -= 1;
        return;
    }
    CloseHandle(thread);
#else
    pthread_t thread;
    if (pthread_create(&thread, NULL, wang_pool_worker, id) != 0) {
        wang_pool.threads -= 1;
        return;
    }
    pthread_detach(thread);
#endif
}

#if defined(_WIN32)
static DWORD WINAPI wang_pool_worker(LPVOID raw) {
    wang_worker_id = (int64_t)(uintptr_t)raw;
    for (;;) {
        w_mutex_lock(&wang_pool.mu);
        while (wang_pool.head == NULL) {
            wang_pool.idle += 1;
            w_cond_wait(&wang_pool.cv, &wang_pool.mu, 1000);
            wang_pool.idle -= 1;
        }
        WPoolNode *node = wang_pool.head;
        wang_pool.head = node->next;
        if (wang_pool.head == NULL) wang_pool.tail = NULL;
        wang_pool.queued -= 1;
        w_mutex_unlock(&wang_pool.mu);
        wang_pool_run(node);
    }
    return 0;
}
#else
static void *wang_pool_worker(void *raw) {
    wang_worker_id = (int64_t)(uintptr_t)raw;
    for (;;) {
        w_mutex_lock(&wang_pool.mu);
        while (wang_pool.head == NULL) {
            wang_pool.idle += 1;
            w_cond_wait(&wang_pool.cv, &wang_pool.mu, 1000);
            wang_pool.idle -= 1;
        }
        WPoolNode *node = wang_pool.head;
        wang_pool.head = node->next;
        if (wang_pool.head == NULL) wang_pool.tail = NULL;
        wang_pool.queued -= 1;
        w_mutex_unlock(&wang_pool.mu);
        wang_pool_run(node);
    }
    return NULL;
}
#endif

/* This QUEUE lock protects the lifetime ticket and ready FIFO, not the
 * task's cancellation/terminal state. Dormant frames do not touch the FIFO. */
static void wang_resume_discard(WResume *frame, int failure, WResume **ready) {
    WTask *task = frame->task;
    int admitted = frame->admitted;
    frame->entry(frame->slots, frame->pc, 2);
    free(frame);
    if (admitted) {
        w_mutex_lock(&wang_pool.mu);
        --wang_pool.resumable;
        w_mutex_unlock(&wang_pool.mu);
    }
    w_mutex_lock(&task->mu);
    task->body_failed |= failure;
    w_mutex_unlock(&task->mu);
    wang_task_finish(task, ready);
    if (admitted) {
        w_mutex_lock(&wang_pool.mu);
        if (--wang_pool.pending == 0) w_cond_broadcast(&wang_pool.cv);
        w_mutex_unlock(&wang_pool.mu);
    }
}

static void wang_resume_discard_batch(WResume *discard) {
    WResume *ready = NULL;
    while (discard != NULL) {
        WResume *next = discard->next;
        wang_resume_discard(discard, 0, &ready);
        discard = next;
    }
    wang_dispatch_resumes(ready);
}

static void wang_dispatch_resumes(WResume *ready) {
    while (ready != NULL) {
        WResume *frame = ready;
        ready = frame->next;
        WTask *task = frame->task;
        w_mutex_lock(&task->mu);
        int cancelled = wang_task_cancel_requested(task);
        int queued = 0;
        if (!cancelled) {
            w_mutex_lock(&wang_pool.mu);
            if (wang_pool.idle == 0 && wang_pool.threads < 32) wang_pool_spawn_worker_locked();
            if (wang_pool.threads > 0) {
                task->ready_resume = frame;
                WPoolNode *node = &frame->node;
                node->next = NULL;
                if (wang_pool.tail == NULL) {
                    wang_pool.head = node;
                } else {
                    wang_pool.tail->next = node;
                }
                wang_pool.tail = node;
                wang_pool.queued += 1;
                queued = 1;
                w_cond_broadcast(&wang_pool.cv);
            }
            w_mutex_unlock(&wang_pool.mu);
        }
        w_mutex_unlock(&task->mu);
        if (!queued) wang_resume_discard(frame, !cancelled, &ready);
    }
}

static void wang_pool_submit(WTask *task) {
    wang_pool_init();
    WPoolNode *node = (WPoolNode *)calloc(1, sizeof(WPoolNode));
    if (node == NULL) wang_runtime_error("out of memory queueing task");
    node->task = task;
    w_mutex_lock(&wang_pool.mu);
    if (!task->detached) {
        task->registry_next = wang_pool.registry;
        wang_pool.registry = task;
    }
    if (wang_pool.tail == NULL) {
        wang_pool.head = node;
    } else {
        wang_pool.tail->next = node;
    }
    wang_pool.tail = node;
    wang_pool.queued += 1;
    ++wang_pool.pending;
    if (wang_pool.idle == 0 && wang_pool.threads < 32) {
        wang_pool_spawn_worker_locked();
    } else {
        w_cond_broadcast(&wang_pool.cv);
    }
    w_mutex_unlock(&wang_pool.mu);
}

static void wang_pool_grow_if_blocked(void) {
    wang_pool_init();
    w_mutex_lock(&wang_pool.mu);
    if (wang_pool.idle == 0 && wang_pool.queued > 0) {
        wang_pool_spawn_worker_locked();
    }
    w_mutex_unlock(&wang_pool.mu);
}

int64_t wang_task_ctx_new(int64_t n, int64_t a0, int64_t a1, int64_t a2, int64_t a3) {
    int64_t *ctx = (int64_t *)calloc(5, sizeof(int64_t));
    if (ctx == NULL) wang_runtime_error("out of memory creating task arguments");
    ctx[0] = n;
    ctx[1] = a0;
    ctx[2] = a1;
    ctx[3] = a2;
    ctx[4] = a3;
    return (int64_t)(intptr_t)ctx;
}

static int64_t wang_submit_task(int64_t entry, int64_t ctx, int64_t token_handle, int detached, int scoped) {
    WTask *task = (WTask *)calloc(1, sizeof(WTask));
    if (task == NULL) wang_runtime_error("out of memory creating task");
    w_mutex_init(&task->mu);
    w_cond_init(&task->cv);
    task->token = token_handle == 0 ? NULL : wang_token(token_handle);
    task->entry = (void (*)(void *))(intptr_t)entry;
    task->ctx = (void *)(intptr_t)ctx;
    task->detached = detached;
    task->fallible = scoped == 2;
    if (scoped && wang_current_task != NULL && !wang_current_task->detached) {
        task->parent = wang_current_task;
        w_mutex_lock(&task->parent->mu);
        task->parent->children++;
        w_mutex_unlock(&task->parent->mu);
    }
    wang_pool_submit(task);
    return detached ? 1 : (int64_t)(intptr_t)task;
}

int64_t wang_task_spawn(int64_t entry, int64_t ctx, int64_t token_handle) {
    return wang_submit_task(entry, ctx, token_handle, 0, 0);
}

int64_t wang_task_spawn_scoped(int64_t entry, int64_t ctx, int64_t token_handle) {
    return wang_submit_task(entry, ctx, token_handle, 0, 1);
}

int64_t wang_task_spawn_fallible(int64_t entry, int64_t ctx, int64_t token_handle) {
    return wang_submit_task(entry, ctx, token_handle, 0, 2);
}

int64_t wang_task_spawn_detached(int64_t entry, int64_t ctx) {
    return wang_submit_task(entry, ctx, 0, 1, 0);
}

static WTask *wang_task(int64_t handle) {
    if (handle == 0) wang_runtime_error("invalid task handle");
    return (WTask *)(intptr_t)handle;
}

int64_t wang_task_spawn_resumable(int64_t entry, int64_t sites, int64_t targets, int64_t edges,
                                  int64_t a0, int64_t a1, int64_t a2, int64_t a3) {
    if (!wang_resume_valid_plan(sites, (uint64_t)targets, (uint64_t)edges)
        || !wang_resume_distinct((uint64_t)targets, a0, a1, a2, a3)) return 0;
    int64_t captures[WANG_RESUME_CAPTURES] = {a0, a1, a2, a3};
    wang_pool_init();
    w_mutex_lock(&wang_pool.mu);
    unsigned mask = WANG_RESUME_TASK_MASK((uint32_t)targets);
    for (unsigned slot = 0; slot < WANG_RESUME_CAPTURES; ++slot) {
        if (!(mask & (1u << slot))) continue;
        WTask *target = wang_pool.registry;
        while (target != NULL && target != (WTask *)(intptr_t)captures[slot]) target = target->registry_next;
        if (target == NULL) {
            w_mutex_unlock(&wang_pool.mu);
            return 0; /* no ownership transferred */
        }
    }
    w_mutex_unlock(&wang_pool.mu);
    WTask *task = (WTask *)calloc(1, sizeof(WTask));
    WResume *frame = (WResume *)calloc(1, sizeof(WResume));
    if (task == NULL || frame == NULL) {
        free(task);
        free(frame);
        return 0;
    }
    w_mutex_init(&task->mu);
    w_cond_init(&task->cv);
    task->fallible = 1;
    frame->task = task;
    frame->sites = (uint32_t)sites;
    frame->targets = (uint64_t)targets;
    frame->edges = (uint64_t)edges;
    unsigned trips = (unsigned)WANG_RESUME_TRIPS((uint32_t)targets);
    frame->remaining = trips == 0 ? 0 : trips - 1;
    frame->pc = 1;
    frame->entry = (int64_t (*)(void *, int64_t, int64_t))(intptr_t)entry;
    frame->slots[0] = a0;
    frame->slots[1] = a1;
    frame->slots[2] = a2;
    frame->slots[3] = a3;
    frame->node.task = task;

    WTask *parent = wang_current_task;
    if (parent != NULL && !parent->detached) {
        task->parent = parent;
        w_mutex_lock(&parent->mu);
        ++parent->children;
        w_mutex_unlock(&parent->mu);
    }
    WTask *target = wang_resume_target(frame, frame->pc);
    w_mutex_lock(&target->mu);
    w_mutex_lock(&wang_pool.mu);
    task->registry_next = wang_pool.registry;
    wang_pool.registry = task;
    if (wang_pool.resumable >= WANG_MAX_RESUMABLE_TASKS) {
        w_mutex_unlock(&wang_pool.mu);
        w_mutex_unlock(&target->mu);
        WResume *ready = NULL;
        wang_resume_discard(frame, 1, &ready);
        wang_dispatch_resumes(ready);
        return (int64_t)(intptr_t)task;
    }
    frame->admitted = 1;
    ++wang_pool.resumable;
    ++wang_pool.pending;
    WResume *ready = NULL;
    wang_resume_arm(frame, &ready);
    w_mutex_unlock(&wang_pool.mu);
    w_mutex_unlock(&target->mu);
    wang_dispatch_resumes(ready);
    return (int64_t)(intptr_t)task;
}

int64_t wang_task_cancel(int64_t handle) {
    WTask *task = wang_task(handle);
    w_mutex_lock(&task->mu);
    int accepted = !task->done && !wang_task_cancel_requested(task);
    WResume *discard = NULL;
    if (accepted) {
        w_cancel_set(&task->requested);
        w_mutex_lock(&wang_pool.mu);
        discard = wang_resume_collect_cancelled();
        w_mutex_unlock(&wang_pool.mu);
    }
    w_mutex_unlock(&task->mu);
    wang_resume_discard_batch(discard);
    return accepted;
}

int64_t wang_task_join(int64_t handle) {
    WTask *task = wang_task(handle);
    for (WTask *caller = wang_current_task; caller != NULL; caller = caller->parent) {
        if (caller == task) return 0;
    }
    w_mutex_lock(&task->mu);
    while (!task->done) {
        if (wang_cancel_check()) {
            w_mutex_unlock(&task->mu);
            return 0;
        }
        wang_pool_grow_if_blocked();
        w_cond_wait(&task->cv, &task->mu, 5);
    }
    int ok = !task->cancelled && !task->failed;
    w_mutex_unlock(&task->mu);
    return ok ? 1 : 0;
}

int64_t wang_task_done(int64_t handle) {
    WTask *task = wang_task(handle);
    w_mutex_lock(&task->mu);
    int done = task->done;
    w_mutex_unlock(&task->mu);
    return done ? 1 : 0;
}

int64_t wang_task_completed(int64_t handle) {
    WTask *task = wang_task(handle);
    w_mutex_lock(&task->mu);
    int done = task->done && !task->cancelled && !task->failed;
    w_mutex_unlock(&task->mu);
    return done ? 1 : 0;
}

int64_t wang_task_cancelled(int64_t handle) {
    WTask *task = wang_task(handle);
    w_mutex_lock(&task->mu);
    int cancelled = task->done ? task->cancelled : wang_task_cancel_requested(task);
    w_mutex_unlock(&task->mu);
    return cancelled;
}

int64_t wang_task_failed(int64_t handle) {
    WTask *task = wang_task(handle);
    w_mutex_lock(&task->mu);
    int failed = task->done && task->failed;
    w_mutex_unlock(&task->mu);
    return failed;
}

int64_t wang_task_failure_pending(void) {
    WTask *task = wang_current_task;
    if (task == NULL) return 0;
    w_mutex_lock(&task->mu);
    int failed = task->body_failed;
    w_mutex_unlock(&task->mu);
    return failed;
}

int64_t wang_task_record_panic(const char *ptr, int64_t len) {
    WTask *task = wang_current_task;
    if (task == NULL || !task->fallible) return 0;
    w_mutex_lock(&task->mu);
    int first = !task->body_failed;
    task->body_failed = 1;
    w_mutex_unlock(&task->mu);
    if (first) {
        fputs("wang: task panic: ", stderr);
        if (len != 0) fwrite(ptr, 1, (size_t)len, stderr);
        fputc('\n', stderr);
        fflush(stderr);
    }
    return 1;
}

void wang_sleep_ms(int64_t ms) {
    while (ms > 0) {
        if (wang_cancel_check()) return;
        int64_t step = ms > 10 ? 10 : ms;
#if defined(_WIN32)
        Sleep((DWORD)step);
#else
        usleep((useconds_t)(step * 1000));
#endif
        ms -= step;
    }
}

int64_t wang_now_ms(void) {
#if defined(_WIN32)
    FILETIME ft;
    GetSystemTimeAsFileTime(&ft);
    ULARGE_INTEGER value;
    value.LowPart = ft.dwLowDateTime;
    value.HighPart = ft.dwHighDateTime;
    return (int64_t)(value.QuadPart / 10000ULL - 11644473600000ULL);
#else
    struct timespec ts;
    clock_gettime(CLOCK_REALTIME, &ts);
    return (int64_t)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
#endif
}
#endif /* !defined(WANG_FREESTANDING) */

/* Private native-test hooks, shared by hosted and freestanding images.
 * Only the synchronous case stack takes this exit; worker delivery remains
 * the scheduler's responsibility. Ordinary program code never polls it. */
void wang_test_begin(void) {
    wang_test_msg[0] = '\0';
    wang_test_failed = 0;
    wang_test_active = 1;
}

int wang_test_failure_pending(void) {
    if (!wang_test_failed || !wang_test_active) return 0;
#if defined(WANG_FREESTANDING)
    return fs_cur_task() == 0;
#else
    return wang_current_task == NULL;
#endif
}



