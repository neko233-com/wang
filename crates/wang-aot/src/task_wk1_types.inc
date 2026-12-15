/* WK1 private translation-unit shapes. Not a runtime selector.
 *
 * Integration prerequisite (f9ee1da): hoist ONE declaration block from
 * runtime.c:1900-1988 + WANG_MAX_RESUMABLE_TASKS, with its fixed-width
 * aliases, AFTER the common resume decoder, BEFORE these types. Neither a
 * second record definition nor a cast of hosted WTask/WResume is valid.
 * The fixture already has those declarations via the real FS translation
 * unit. All types here are internal; no symbols, allocation or global state.
 */
#if !defined(_WIN64) || !(defined(_M_X64) || defined(__x86_64__))
#error "WK1 requires Win64 x64"
#endif
#if defined(WANG_PRIVATE_SERIAL_I32_V1) && (defined(WANG_FS_OWNED_PACKET_V1) || defined(WANG_FS_CASE_V1) || defined(WANG_FS_CASE_LINKED_V2))
#error "WK1 serial V1 and owned-case objects are separate"
#endif
#if !defined(WANG_FREESTANDING) && (defined(WANG_PRIVATE_SERIAL_I32_V1) || defined(WANG_FS_OWNED_PACKET_V1) || defined(WANG_FS_CASE_V1) || defined(WANG_FS_CASE_LINKED_V2))
#error "WK1 does not transfer private modes to the pool"
#endif

typedef long long WkI64;
typedef unsigned long long WkU64;
typedef unsigned int WkU32;
typedef FsTaskRec WkTask;
typedef FsResume WkFrame;
typedef FsResumeDelivery WkDelivery;

/* Use the same compile-time array checks as the FS packet/serial records;
 * no CRT stddef, Windows declarations, packing directives or pointer math. */
typedef char WkWidths[(sizeof(void *) == 8 && sizeof(WkI64) == 8 &&
    sizeof(WkU64) == 8 && sizeof(WkU32) == 4 && sizeof(WkDelivery) == 4) ? 1 : -1];
typedef char WkLayout[(WANG_RESUME_CAPTURES == 4 && WANG_RESUME_SPILLS == 12 &&
    WANG_RESUME_SITES == 8 && WANG_RESUME_FRAME_SLOTS == 18 &&
    sizeof(((WkFrame *)0)->slots) == 144 && WANG_MAX_RESUMABLE_TASKS == 256) ? 1 : -1];
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
/* FsSerialFits in serial_i32_fs.inc additionally covers the actual descriptor. */
typedef char WkSerialLayout[(sizeof(WkTask) == 152 && sizeof(WkFrame) == 248 &&
    WANG_RESUME_I32_VALUE == 14 && WANG_RESUME_I32_KIND == 15) ? 1 : -1];
#else
typedef char WkFrameLayout[sizeof(WkFrame) == 240 ? 1 : -1];
#if defined(WANG_FS_CASE_LINKED_V2)
typedef char WkCaseLayout[(sizeof(WkTask) == 200 && sizeof(FsCaseBatch) == 24) ? 1 : -1];
#elif defined(WANG_FS_CASE_V1)
typedef char WkCaseLayout[sizeof(WkTask) == 152 ? 1 : -1];
#else
typedef char WkTaskLayout[sizeof(WkTask) == 128 ? 1 : -1];
#endif
#endif

/* Machine status is not a task outcome, channel value, or public error. */
typedef enum {
    WK_SITE_OK, WK_SITE_INIT, WK_SITE_ALLOC, WK_SITE_QUEUE, WK_SITE_THREAD,
    WK_SITE_TLS_GET, WK_SITE_TLS_SET, WK_SITE_TLS_CLEAR, WK_SITE_WAIT,
    WK_SITE_SIGNAL, WK_SITE_CLOSE, WK_SITE_SERVICE, WK_SITE_CONTRACT
} WkSite;
typedef enum { WK_NONE, WK_WIN32, WK_HRESULT, WK_CRT, WK_INTERNAL } WkSource;
typedef struct {
    WkSite site;
    WkSource source;
    WkU32 code;
    int has_code; /* unknown is not a synthesized GetLastError() == 0 */
} WkStatus;

typedef enum { WK_NO_WORK, WK_RAW, WK_PACKET, WK_RESUME, WK_SERIAL } WkKind;
typedef enum {
    WK_NO_ROLE, WK_ORDINARY, WK_OWNED, WK_JOIN, WK_TIMER_START, WK_TIMER_JOIN,
    WK_SERIAL_PARENT, WK_SERIAL_LEAF
} WkRole;
typedef struct {
    WkKind kind;
    WkTask *task;
    WkFrame *frame; /* only RESUME and SERIAL; never a target handle */
} WkWork;

/* Hosted-only FIFO storage, never embedded in WkTask or WkFrame. The
 * consumer moves work off the queue under Q and drops Q before crossing G.
 * No logical worker ID travels with a node or gets used as an OS handle. */
typedef struct WkQueueNode {
    WkWork work;
    struct WkQueueNode *next;
} WkQueueNode;
typedef struct {
    WkKind kind;
    WkQueueNode *node; /* null for FS; reset to WK_NO_WORK/null on transfer */
} WkPrepared;
typedef struct {
    int accepted; /* irrevocable even on subsequent cleanup failure */
    WkStatus status;
} WkSubmission;

/* Stack only. Do not copy an open activation, store it in a FIFO, or
 * substitute it for FsCaseLease, FsSerialLease, a token, or root authority. */
typedef struct {
    WkWork work;
    WkRole role;
    WkI64 pc; /* meaningful only for a frame; signed for serial leaves */
    WkI64 worker_id;
    int open;
} WkActivation;

typedef enum {
    WK_CALLER_OWNS,       /* no receipt/debt/release */
    WK_TAKEN_REJECTED,    /* real receipt; run release-only + fail, no charge */
    WK_TICKET_ADMITTED    /* one charge across ALL subsequent re-arms */
} WkAdmission;

/* An owner has one pre-reserved disposition at a time. Not a queue link,
 * retry permit, or extra activation. The tag selects exactly ONE live
 * arm. The frame can only be freed after a proved zero release return;
 * afterwards only the immortal receipt is retained. The token is
 * borrowed, never closed/cancelled again by this record. */
typedef enum {
    WK_DEBT_NONE,
    WK_DEBT_CAPTURED,    /* preflight did not grant release */
    WK_DEBT_IN_RELEASE,  /* entered; no verified return, NEVER repeat */
    WK_DEBT_VERIFYING,   /* one synchronous handoff under G */
    WK_DEBT_RELEASED,    /* captures and storage gone; terminal unproved */
    WK_DEBT_TOKEN        /* real accepted token; sweep not committed */
} WkDebtPhase;
typedef struct {
    union { WkFrame *frame; WkTask *body; WkI64 token; } source;
    WkDebtPhase phase;
    WkAdmission admission;
    int failed;
} WkJoinDebt;
typedef char WkJoinDebtBound[sizeof(WkJoinDebt) <= 24 ? 1 : -1];

typedef enum {
    WK_REQUEST_REFUSED,   /* no request, no transfer */
    WK_REQUEST_UNCHANGED, /* already terminal/requested */
    WK_REQUEST_APPLIED,   /* request and complete sweep; still drain batch */
    WK_REQUEST_HELD       /* token accepted; outstanding debt retained */
} WkRequest;
typedef struct {
    WkRequest request; /* exactly APPLIED or HELD means a new request won */
    WkStatus status;   /* independent of the acceptance decision */
    int held;          /* retained batch; do NOT retry an accepted request */
} WkCancellation;

/* Each list is single-consumer. These are handoffs, NOT new registrations. */
typedef struct {
    WkFrame *ready;
    WkFrame *discard;
    WkJoinDebt debt;
#if defined(WANG_FS_CASE_LINKED_V2)
    FsCaseBatch notify; /* acknowledgement by the original terminal publisher */
#endif
} WkBatch;

/* Never infer N from an empty list pair alone. Read only the current
 * owner's live record, or after an explicit synchronization handoff. */
static int wk_batch_pending(const WkBatch *batch) {
#if defined(WANG_FS_CASE_LINKED_V2)
    if (batch->notify.head || batch->notify.epoch || batch->notify.id) return 1;
#endif
    return batch->debt.phase != WK_DEBT_NONE || batch->ready || batch->discard;
}

/* Private ring; the executor's owning channel allocation begins with this
 * exact member, followed by its real synchronization storage. No casts of
 * old FsChan/WChannel, no Windows headers, no fabricated opaque lock sizes.
 * Only an initialized same-mode channel may be projected to a Wang handle. */
typedef struct {
    WkI64 *data;
    WkU32 cap, len, head;
    int closed;
} WkChannel;
typedef enum { WK_NO_GATE, WK_GRAPH, WK_CHANNEL, WK_SELECTOR } WkGate;
typedef struct {
    WkGate gate;
    WkChannel *channel; /* iff WK_CHANNEL. G and S have distinct singletons. */
} WkWaitKey;
typedef enum { WK_NOT_WAITED, WK_WOKEN, WK_TIMEOUT, WK_WAIT_FAULT } WkWaitTag;
typedef struct {
    WkWaitTag tag;
    WkStatus status;
} WkWait;
typedef enum {
    WK_INVALID, WK_VALUE, WK_SENT, WK_EMPTY, WK_FULL, WK_CLOSED, WK_CANCELLED,
    WK_CHANNEL_FAULT
} WkChannelTag;
typedef struct {
    WkChannelTag tag;
    WkI64 value; /* read only for WK_VALUE, including the integer zero */
    WkStatus status;
} WkChannelResult;
