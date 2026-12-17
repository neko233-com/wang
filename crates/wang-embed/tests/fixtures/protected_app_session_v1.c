/* Owned test host for the optional protected SDK, never a deployment provider.
 * No filesystem actions: a bounded independent fixture runner supplies stdin
 * and retains the exact enrolled record between two separate C processes.
 */
#include "wang_protected_app.h"
#ifdef NDEBUG
#error The fixture requires its assertions
#endif
#include <assert.h>
#include <stdio.h>
#include <string.h>

#define CAP WANG_PROTECTED_APP_WIRE_LIMIT_V1
#define RB WANG_PROTECTED_APP_RECORD_BYTES_V1

typedef struct {
    uint8_t pin[32];
    uint8_t wire[CAP];
    size_t len;
    int staged;
} Wire;

typedef struct {
    WangProtectedConfigV1 config;
    WangProtectedSlotV1 current;
    Wire a, b;
    uint8_t secret[32], binding[32];
    int owns, txn, replace_count, release_count, step, resume, short_read, unavailable;
    unsigned lost_b_observation; /* 1 ack lost, 2 exact slot read, 3 exact wire reread */
} Fixture;

static Fixture fixture; /* bounded C amounts, no externally sized allocation */

static int nibble(char ch) {
    if (ch >= '0' && ch <= '9') return ch - '0';
    if (ch >= 'a' && ch <= 'f') return ch - 'a' + 10;
    return -1;
}

static size_t input(uint8_t *out, size_t max) {
    static char line[2u * CAP + 2u];
    size_t len, i;
    assert(max <= CAP);
    assert(fgets(line, sizeof(line), stdin) != NULL);
    len = strlen(line);
    assert(len > 0 && line[len - 1] == '\n');
    --len;
    assert(len > 0 && (len & 1u) == 0 && len / 2u <= max);
    for (i = 0; i < len; i += 2u) {
        int hi = nibble(line[i]), lo = nibble(line[i + 1]);
        assert(hi >= 0 && lo >= 0);
        out[i / 2u] = (uint8_t)((hi << 4) | lo);
    }
    return len / 2u;
}

static void hex(const uint8_t *bytes, size_t len) {
    size_t i;
    for (i = 0; i < len; ++i) printf("%02x", (unsigned)bytes[i]);
}

static int32_t acquire(void *user, const uint8_t *binding, void **owner) {
    Fixture *f = user;
    assert(!f->txn && !f->owns);
    if (memcmp(binding, f->binding, 32)) return 1;
    f->owns = 1;
    *owner = f;
    return 0;
}

static void release(void *owner) {
    Fixture *f = owner;
    assert(f->owns && !f->txn);
    f->owns = 0;
    ++f->release_count;
}

static int32_t begin(void *owner, void **txn) {
    Fixture *f = owner;
    assert(f->owns && !f->txn);
    f->txn = 1;
    *txn = f;
    return 0;
}

static void end(void *txn) {
    Fixture *f = txn;
    assert(f->owns && f->txn);
    assert(f->lost_b_observation == 0 || f->lost_b_observation == 3);
    f->txn = 0;
}

static int32_t slot(void *txn, WangProtectedSlotV1 *out) {
    Fixture *f = txn;
    assert(f->owns && f->txn);
    if (f->unavailable) return 1;
    *out = f->current;
    if (f->lost_b_observation == 1) {
        assert(f->replace_count == 2 && f->b.staged);
        assert(out->kind == WANG_PROTECTED_ENROLLED && !out->reserved);
        f->lost_b_observation = 2;
    }
    return 0;
}

static Wire *lookup(Fixture *f, const uint8_t *pin) {
    if (!memcmp(pin, f->a.pin, 32)) return &f->a;
    if (!memcmp(pin, f->b.pin, 32)) return &f->b;
    return NULL;
}

static int32_t read_wire(void *txn, const uint8_t *pin, uint8_t *out, size_t cap, size_t *len) {
    Fixture *f = txn;
    Wire *w = lookup(f, pin);
    assert(f->owns && f->txn && cap <= CAP);
    if (!w || !w->staged || w->len > cap) return 1;
    *len = w->len - (size_t)f->short_read;
    memcpy(out, w->wire, *len);
    if (f->lost_b_observation == 2 && w == &f->b && *len == w->len) {
        f->lost_b_observation = 3;
    }
    return 0;
}

static int32_t stage(void *txn, const uint8_t *pin, const uint8_t *bytes, size_t len) {
    Fixture *f = txn;
    Wire *w = lookup(f, pin);
    assert(f->owns && f->txn);
    if (!w || w->len != len || memcmp(w->wire, bytes, len)) return 1;
    w->staged = 1;
    return 0;
}

static int32_t replace(void *txn, const WangProtectedSlotV1 *old, const WangProtectedSlotV1 *next) {
    Fixture *f = txn;
    assert(f->owns && f->txn);
    assert(next->kind == WANG_PROTECTED_ENROLLED && !next->reserved);
    if (old->kind != f->current.kind || old->reserved != f->current.reserved
        || memcmp(old->data, f->current.data, RB)) return 1;
    assert(!f->resume && f->replace_count < 2);
    f->current = *next;
    ++f->replace_count;
    /* B is committed but loses its acknowledgement. Reobserve the whole
       exact slot; don't silently assume an error restores the old release. */
    if (f->replace_count == 2) {
        assert(f->b.staged && f->lost_b_observation == 0);
        f->lost_b_observation = 1;
        return 1;
    }
    return 0;
}

static void offer(WangProtectedActionV1 *action, uint8_t *out, size_t cap, const Wire *w, int tamper) {
    assert(w->len > 0 && w->len <= cap);
    action->kind = WANG_PROTECTED_OFFER;
    action->wire_len = w->len;
    memcpy(out, w->wire, w->len);
    if (tamper) out[w->len - 1u] ^= 1u;
}

static int32_t drive(void *user, const WangProtectedEventV1 *e, WangProtectedActionV1 *action,
                     uint8_t *out, size_t cap) {
    Fixture *f = user;
    int step = f->step++;
    assert(f->owns && !f->txn && cap == CAP && !e->reserved && !action->reserved);
    if (step == 0) {
        assert(e->kind == WANG_PROTECTED_OPENED && e->status == WANG_PROTECTED_OK);
        assert(e->sequence == (uint64_t)(f->resume ? 42 : 41));
        assert(wang_embed_protected_session_v1(0, 0, 0, 0, 0, 0, NULL, NULL, NULL, 0, NULL, 0, NULL, NULL)
            == WANG_PROTECTED_REENTRANT);
        action->kind = WANG_PROTECTED_RUN;
    } else if (f->resume) {
        assert(step == 1 && e->kind == WANG_PROTECTED_RETURNED && e->entry == 905);
        offer(action, out, cap, &f->a, 0);
        /* A must not be applied to this controller either. */
    } else if (step == 1) {
        assert(e->kind == WANG_PROTECTED_RETURNED && e->entry == 42 && e->sequence == 41);
        action->kind = WANG_PROTECTED_RUN;
    } else if (step == 2) {
        assert(e->kind == WANG_PROTECTED_REFUSED && e->status == WANG_PROTECTED_ORDER_REFUSED
            && e->sequence == 41 && f->replace_count == 1);
        offer(action, out, cap, &f->b, 1);
    } else if (step == 3) {
        assert(e->kind == WANG_PROTECTED_REFUSED && e->status == WANG_PROTECTED_OFFER_REFUSED
            && e->sequence == 41 && f->replace_count == 1 && !f->b.staged);
        offer(action, out, cap, &f->b, 0);
    } else if (step == 4) {
        assert(e->kind == WANG_PROTECTED_RELOADED && e->sequence == 42 && f->replace_count == 2);
        assert(f->lost_b_observation == 3);
        offer(action, out, cap, &f->a, 0);
    } else if (step == 5) {
        assert(e->kind == WANG_PROTECTED_REFUSED && e->status == WANG_PROTECTED_ORDER_REFUSED
            && e->sequence == 42 && f->replace_count == 2);
        action->kind = WANG_PROTECTED_RUN;
    } else {
        assert(step == 6 && e->kind == WANG_PROTECTED_RETURNED && e->entry == 47 && e->sequence == 42);
        action->kind = WANG_PROTECTED_END;
    }
    return 0;
}

static int32_t drive_resume(void *user, const WangProtectedEventV1 *e, WangProtectedActionV1 *action,
                            uint8_t *out, size_t cap) {
    Fixture *f = user;
    if (f->step == 2) {
        assert(f->owns && !f->txn);
        assert(e->kind == WANG_PROTECTED_REFUSED && e->status == WANG_PROTECTED_ORDER_REFUSED
            && e->sequence == 42 && f->replace_count == 0);
        ++f->step;
        action->kind = WANG_PROTECTED_END;
        return 0;
    }
    return drive(user, e, action, out, cap);
}

static int32_t session(Fixture *f, int bootstrap) {
    WangProtectedProviderV1 provider = { f, acquire, release, begin, end, slot, read_wire, stage, replace };
    return wang_embed_protected_session_v1(WANG_PROTECTED_APP_ABI_V1, sizeof(f->config), sizeof(provider),
        sizeof(WangProtectedSlotV1), sizeof(WangProtectedActionV1), sizeof(WangProtectedEventV1),
        &f->config, &provider, bootstrap ? f->a.wire : NULL, bootstrap ? f->a.len : 0,
        f->secret, sizeof(f->secret), f->resume ? drive_resume : drive, f);
}

int main(int argc, char **argv) {
    Fixture *f = &fixture;
    WangProtectedConfigV1 *p = &f->config;
    assert(argc == 2);
    if (strcmp(argv[1], "resume") == 0) f->resume = 1;
    else assert(strcmp(argv[1], "transition") == 0);

    p->transport = WANG_PROTECTED_ENCRYPTED;
    p->epoch = 9;
    memset(p->recipient, 94, sizeof(p->recipient));
    memcpy(p->product, "game", 4);
    p->product_len = 4;
    memcpy(p->channel, "stable", 6);
    p->channel_len = 6;
    assert(input(p->profile_sha256, 32) == 32);
    assert(input(p->publisher_ed25519, 32) == 32);
    assert(input(p->credential_id, 32) == 32);
    assert(input(f->secret, 32) == 32);
    assert(input(f->binding, 32) == 32);
    assert(input(f->a.pin, 32) == 32);
    assert(input(f->b.pin, 32) == 32);
    assert(memcmp(f->a.pin, f->b.pin, 32));
    f->a.len = input(f->a.wire, CAP);
    f->b.len = input(f->b.wire, CAP);
    assert(f->a.len <= 2000 && f->b.len <= 2000);
    if (f->resume) {
        WangProtectedSlotV1 original;
        assert(input(f->current.data, RB) == RB);
        f->current.kind = WANG_PROTECTED_ENROLLED;
        f->b.staged = 1;
        original = f->current;
        assert(getchar() == EOF && !ferror(stdin));

        f->unavailable = 1;
        assert(session(f, 0) == WANG_PROTECTED_UNAVAILABLE);
        assert(f->step == 0 && f->replace_count == 0 && !f->owns && !f->txn);
        f->unavailable = 0;
        f->short_read = 1;
        assert(session(f, 0) == WANG_PROTECTED_UNAVAILABLE);
        assert(f->step == 0 && f->replace_count == 0 && !f->owns && !f->txn);
        f->short_read = 0;
        assert(session(f, 0) == WANG_PROTECTED_OK);
        assert(f->step == 3 && f->replace_count == 0 && !f->owns && !f->txn && f->release_count == 3);
        assert(original.kind == f->current.kind && !memcmp(original.data, f->current.data, RB));
        puts("WANG_PROTECTED_C_REOPEN/1 sequence=42 cold=905");
    } else {
        f->current.kind = WANG_PROTECTED_FRESH;
        memcpy(f->current.data, f->a.pin, 32);
        assert(getchar() == EOF && !ferror(stdin));
        assert(session(f, 1) == WANG_PROTECTED_OK);
        assert(f->step == 7 && f->replace_count == 2 && !f->owns && !f->txn && f->release_count == 1);
        assert(f->current.kind == WANG_PROTECTED_ENROLLED);
        fputs("WANG_PROTECTED_C_TRANSITION/1 A=42 B=47 record=", stdout);
        hex(f->current.data, RB);
        putchar('\n');
    }
    return ferror(stdout) ? 1 : 0;
}
