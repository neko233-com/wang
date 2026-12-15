/* Win64 test-only link companion for float32_column_storage.wang.txt.
 * Reuse the real FS entry, allocator and arena. Only the Types-side imported
 * allocator is observed; the FS total request count is an independent veto.
 * One thread, no plugins, host callbacks, freeing or recycling in this slice. */
#if !defined(_WIN64) || !defined(WANG_FREESTANDING) || !defined(WANG_COLUMN_SOURCE_MARKER)
#error Private column measurement needs the matching freestanding source marker
#endif
#define main column_probe_main
#define wang_rt_alloc column_original_alloc
#include "../../src/runtime.c"
#undef wang_rt_alloc
#undef main

void WANG_COLUMN_SOURCE_MARKER(void) {}

/* The test linker checks the internal Wang signatures and definitions. */
extern fs_i64 wang_m0__make(fs_i64 rows);
extern void wang_m0__write_samples(fs_i64 column);
extern void wang_m0__read_samples(fs_i64 column);
extern fs_i64 wang_obj_type(fs_i64 owner);
extern fs_i64 wang_obj_get(fs_i64 owner, fs_i64 index);

typedef struct {
    fs_ptr ptr;
    fs_size_t requested, rounded;
} ColumnBlock;

typedef struct {
    ColumnBlock blocks[4];
    fs_size_t count, failed, rows, max_request, new_arenas, reserve_request;
    fs_i64 object;
    fs_u64 type_id, length, capacity, write_allocs, read_allocs;
    ColumnBlock *owner, *fields, *descriptor, *data;
} ColumnReceipt;

static ColumnReceipt observations[2];
static ColumnReceipt *collecting;

void *wang_rt_alloc(fs_size_t size) {
    ColumnReceipt *r = collecting;
    fs_ptr old = fs_arena;
    fs_size_t used = fs_arena_used;
    fs_ptr p = column_original_alloc(size);
    if (!r) return p;

    /* Reject reuse or unaccounted arena movement, rather than giving a
     * recycled block a second header charge. Locate the real header only
     * inside the verified, freshly advanced extent of the current arena. */
    fs_size_t start = old == fs_arena ? used : 0;
    if (!p || !fs_arena || r->count >= 4 || fs_arena_used > fs_arena_len ||
        start > fs_arena_used || fs_arena_used - start < sizeof(FsHdr) ||
        start % 8 || (fs_size_t)p % 8) {
        r->failed = 1;
        return p;
    }
    FsHdr *h = (FsHdr *)((fs_u8 *)fs_arena + start);
    fs_size_t available = fs_arena_used - start - sizeof(FsHdr);
    if (p != (void *)(h + 1) || h->kind != 1 || h->size != available ||
        available < size || available % 16) {
        r->failed = 1;
        return p;
    }
    if (old != fs_arena) {
        r->new_arenas++;
        r->reserve_request += fs_arena_len;
    }
    ColumnBlock *block = &r->blocks[r->count++];
    block->ptr = p;
    block->requested = size;
    block->rounded = available;
    if (size > r->max_request) r->max_request = size;
    return p;
}

/* Addresses from the object are lookup keys only. Every subsequent read uses
 * a returned, live pointer whose full requested extent was proven above. */
static ColumnBlock *claim(ColumnReceipt *r, fs_u64 key, fs_size_t bytes, unsigned *mask) {
    for (unsigned i = 0; i < 4; ++i) {
        ColumnBlock *b = &r->blocks[i];
        if ((fs_u64)b->ptr != key) continue;
        if ((*mask & (1u << i)) || b->requested != bytes) return 0;
        *mask |= 1u << i;
        return b;
    }
    return 0;
}

static int inspect(ColumnReceipt *r, int written) {
    /* Same-source runtime_types.c WangObj, two slot_t fields, TWangStr.
     * Copy words instead of aliasing distinct C struct types. */
    fs_u64 object[3], fields[2], bytes[3];
    unsigned seen = 0;
    ColumnBlock *owner = claim(r, (fs_u64)r->object, sizeof(object), &seen);
    if (!owner) return 0;
    wang_memcpy(object, owner->ptr, sizeof(object));
    if (object[0] != 2 || !object[2]) return 0;
    ColumnBlock *slots = claim(r, object[1], sizeof(fields), &seen);
    if (!slots) return 0;
    wang_memcpy(fields, slots->ptr, sizeof(fields));
    if (fields[0] != r->rows) return 0;
    ColumnBlock *desc = claim(r, fields[1], sizeof(bytes), &seen);
    if (!desc) return 0;
    wang_memcpy(bytes, desc->ptr, sizeof(bytes));
    fs_size_t length = r->rows * 4;
    if (bytes[1] != length || bytes[2] != length) return 0;
    ColumnBlock *data = claim(r, bytes[0], length + 1, &seen);
    if (!data || seen != 15 || owner->rounded != 32 || slots->rounded != 32 ||
        desc->rounded != 32 || data->rounded != (length == 20 ? 32 : 4000016)) return 0;
    if ((fs_u64)wang_obj_type(r->object) != object[2] ||
        (fs_u64)wang_obj_get(r->object, 0) != fields[0] ||
        (fs_u64)wang_obj_get(r->object, 1) != fields[1]) return 0;

    if (written) {
        if (r->owner != owner || r->fields != slots || r->descriptor != desc ||
            r->data != data || r->type_id != object[2]) return 0;
    } else {
        r->owner = owner;
        r->fields = slots;
        r->descriptor = desc;
        r->data = data;
        r->type_id = object[2];
        r->length = bytes[1];
        r->capacity = bytes[2];
    }
    const fs_u8 *raw = (const fs_u8 *)data->ptr;
    if (raw[length] != 0) return 0; /* extra terminator, never usable capacity */
    for (fs_size_t row = 0; row < r->rows; ++row) {
        fs_u32 actual, expected = 0;
        if (written) {
            if (row == 0) expected = 0x3fc00000u;
            if (row == r->rows / 2) expected = 0xc1480000u;
            if (row == r->rows - 1) expected = 0x80000000u;
        }
        wang_memcpy(&actual, raw + row * 4, sizeof(actual));
        if (actual != expected) return 0;
    }
    return 1;
}

static int observe_column(ColumnReceipt *r, fs_size_t rows) {
    fs_u64 before = fs_stat_alloc_n;
    r->rows = rows;
    collecting = r;
    r->object = wang_m0__make((fs_i64)rows);
    collecting = 0;
    /* Any direct FS allocation or release invalidates the window. No
     * process byte deltas, and no reads after a free, even if reallocated. */
    if (r->failed || r->count != 4 || r->max_request != (rows == 5 ? 24 : 4000001) ||
        r->new_arenas != 1 || fs_stat_alloc_n != before + r->count ||
        fs_stat_free_n || !inspect(r, 0)) return 1;
    fs_u64 constructed = fs_stat_alloc_n;
    wang_m0__write_samples(r->object);
    r->write_allocs = fs_stat_alloc_n - constructed;
    if (r->write_allocs || fs_stat_free_n || !inspect(r, 1)) return 2;
    wang_m0__read_samples(r->object);
    r->read_allocs = fs_stat_alloc_n - constructed;
    if (r->read_allocs || fs_stat_free_n || !inspect(r, 1)) return 3;
    return 0;
}

static int report(const ColumnReceipt *r) {
    char text[640];
    fs_size_t n = 0, rounded = 0;
    for (unsigned i = 0; i < 4; ++i) rounded += r->blocks[i].rounded;
#define FIELD(label, value) do { \
    if (n + sizeof(label) + 20 > sizeof(text)) return 0; \
    wang_memcpy(text + n, label, sizeof(label) - 1); n += sizeof(label) - 1; \
    fs_format_u64(text, &n, sizeof(text), (value)); \
} while (0)
    FIELD("column-fs/1 rows=", r->rows);
    FIELD(" type_id=", r->type_id);
    FIELD(" len=", r->length);
    FIELD(" cap=", r->capacity);
    FIELD(" owner=", r->owner->requested);
    FIELD(" fields=", r->fields->requested);
    FIELD(" descriptor=", r->descriptor->requested);
    FIELD(" data_request=", r->data->requested);
    FIELD(" max_request=", r->max_request);
    FIELD(" owner_bucket=", r->owner->rounded);
    FIELD(" fields_bucket=", r->fields->rounded);
    FIELD(" descriptor_bucket=", r->descriptor->rounded);
    FIELD(" data_bucket=", r->data->rounded);
    FIELD(" data_addr_mod16=", (fs_size_t)r->data->ptr % 16);
    FIELD(" fresh=", r->count);
    FIELD(" write_allocs=", r->write_allocs);
    FIELD(" read_allocs=", r->read_allocs);
    FIELD(" fs_header_each=", sizeof(FsHdr));
    FIELD(" block_bytes=", rounded + r->count * sizeof(FsHdr));
    FIELD(" new_arena_request=", r->reserve_request);
#undef FIELD
    fs_dword sent = 0;
    text[n++] = '\n';
    return WriteFile(GetStdHandle(FS_STD_OUTPUT), text, (fs_dword)n, &sent, 0) && sent == n;
}

fs_i32 column_probe_main(fs_i32 argc, char **argv) {
    (void)argc;
    (void)argv;
    if (sizeof(FsHdr) != 24 || fs_stat_alloc_n || fs_stat_free_n) return 10;
    int small = observe_column(&observations[0], 5);
    if (small) return 10 + small;
    int million = observe_column(&observations[1], 1000000);
    if (million) return 20 + million;
    /* The earlier column must remain intact across subsequent arena growth. */
    if (fs_stat_alloc_n != 8 || fs_stat_free_n ||
        observations[0].type_id != observations[1].type_id ||
        !inspect(&observations[0], 1)) return 30;
    return report(&observations[0]) && report(&observations[1]) ? 0 : 31;
}
