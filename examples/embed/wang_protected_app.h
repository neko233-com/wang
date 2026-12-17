/* Optional Win64/MSVC finite protected App embedding pilot.
 * Only the separately enabled protected-app-v1 build exports this API.
 * This is not WangEngine, a default trust store, or native ROLE/ON.
 */
#ifndef WANG_PROTECTED_APP_H
#define WANG_PROTECTED_APP_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define WANG_PROTECTED_APP_ABI_V1 1u
#define WANG_PROTECTED_APP_WIRE_LIMIT_V1 16384u
#define WANG_PROTECTED_APP_RECORD_BYTES_V1 112u
#define WANG_PROTECTED_APP_BINDING_BYTES_V1 32u

enum {
    WANG_PROTECTED_SIGNED = 1, WANG_PROTECTED_ENCRYPTED = 2
};
enum {
    WANG_PROTECTED_FRESH = 1, WANG_PROTECTED_ENROLLED = 2
};
enum {
    WANG_PROTECTED_RUN = 1, WANG_PROTECTED_OFFER = 2, WANG_PROTECTED_END = 3
};
enum {
    WANG_PROTECTED_OPENED = 1, WANG_PROTECTED_RETURNED = 2, WANG_PROTECTED_RELOADED = 3,
    WANG_PROTECTED_METADATA_ONLY = 4, WANG_PROTECTED_REFUSED = 5
};
enum {
    WANG_PROTECTED_OK = 0, WANG_PROTECTED_BAD_ABI = 1, WANG_PROTECTED_INVALID = 2,
    WANG_PROTECTED_UNAVAILABLE = 3, WANG_PROTECTED_OFFER_REFUSED = 4,
    WANG_PROTECTED_ORDER_REFUSED = 5, WANG_PROTECTED_INELIGIBLE = 6,
    WANG_PROTECTED_QUARANTINED = 7, WANG_PROTECTED_REENTRANT = 8,
    WANG_PROTECTED_DRIVER_STOPPED = 9
};

typedef struct {
    uint32_t transport;
    uint32_t epoch;
    uint8_t profile_sha256[32];
    uint8_t publisher_ed25519[32];
    uint8_t credential_id[32];
    uint8_t recipient[16];
    uint32_t product_len;
    uint32_t channel_len;
    uint8_t product[63];
    uint8_t channel[63];
} WangProtectedConfigV1;

/* Fresh: exact independently provisioned bootstrap SHA-256 then zero fill.
 * Enrolled: all 112 opaque bytes, not caller-parsed. No absent/empty Fresh.
 */
typedef struct {
    uint32_t kind;
    uint32_t reserved;
    uint8_t data[WANG_PROTECTED_APP_RECORD_BYTES_V1];
} WangProtectedSlotV1;

typedef struct {
    uint32_t kind;
    uint32_t reserved;
    size_t wire_len;
} WangProtectedActionV1;

typedef struct {
    uint32_t kind;
    int32_t status;
    int32_t entry; /* meaningful only for RETURNED */
    uint32_t reserved;
    uint64_t sequence;
    uint8_t inner_sha256[32];
} WangProtectedEventV1;

/* Provider is the host's separately authenticated deployment authority,
 * not a source of untrusted input. It MUST protect the authoritative slot
 * from stale/replayed updates and hold an exclusive owner for the entire
 * session, not just each transaction. No timeout-only takeover. A directory
 * which can be rolled back by the attacker is not an authority.
 *
 * acquire uses Wang's exact opaque 32-byte deployment binding issued
 * against independent provisioned config. begin pins that owner and slot.
 * On success acquire and begin return non-null tokens; on failure they do
 * not transfer ownership. End/release run exactly once for acquired tokens
 * in transaction-before-owner order, on the entering thread.
 *
 * All status-bearing callbacks return 0 only on success. slot returns the
 * authoritative whole slot, or nonzero for unavailable/corrupt/missing;
 * a failed observation must never be presented as Fresh. read_wire copies
 * one complete immutable wire identified by the given 32-byte digest, no
 * more than cap, setting out_len only on success. stage_wire publishes
 * exact immutable bytes or verifies an identical existing object. replace
 * is the whole-slot conditional operation under the same transaction; a
 * nonzero acknowledgement cannot prove rollback. Wang re-observes.
 */
typedef struct {
    void *user;
    int32_t (*acquire)(void *user, const uint8_t *binding_sha256, void **owner);
    void (*release)(void *owner);
    int32_t (*begin)(void *owner, void **txn);
    void (*end)(void *txn);
    int32_t (*slot)(void *txn, WangProtectedSlotV1 *out);
    int32_t (*read_wire)(void *txn, const uint8_t *digest, uint8_t *out, size_t cap, size_t *out_len);
    int32_t (*stage_wire)(void *txn, const uint8_t *digest, const uint8_t *bytes, size_t len);
    int32_t (*replace)(void *txn, const WangProtectedSlotV1 *prior, const WangProtectedSlotV1 *next);
} WangProtectedProviderV1;

/* Outside transactions, the driver sees the last result and selects one
 * action; zero status accepts the action. Only OFFER writes a complete
 * wire into the caller-provided scratch buffer; set wire_len exactly.
 * RUN and END require wire_len=0. All reserved fields are zero.
 */
typedef int32_t (*WangProtectedDriveV1)(void *user, const WangProtectedEventV1 *previous,
    WangProtectedActionV1 *action, uint8_t *wire, size_t cap);

/* Pure public-config derivation for out-of-band provisioning. The output
 * is the exact opaque binding passed to acquire for the same finite App
 * configuration; it does not authenticate a caller, create Fresh state or
 * authorize loading. Pass no archive-selected configuration.
 *
 * Pass the V1 version, exact config size, a valid aligned initialized config
 * and exactly 32 writable output bytes disjoint from config. Signed transport
 * requires zero recipient, epoch and credential ID; encrypted requires all
 * three nonzero. It takes no root key, calls no provider, and leaves the
 * output untouched on refusal.
 */
int32_t wang_embed_protected_deployment_binding_v1(
    uint32_t version, size_t config_size, const WangProtectedConfigV1 *config,
    uint8_t *out_binding, size_t out_binding_len);

/* Synchronous, explicitly blocking as long as the driver's choices take.
 * Valid natural C layout and correctly sized, aligned initialized inputs
 * required. After V1 and size negotiation no pointer is authenticated.
 * The library copies config/inputs, and callbacks access borrowed pointers
 * only during the callback on the calling thread. Do not retain, change
 * pointed-to inputs, overrun outputs, unwind, throw, longjmp, or call from
 * a detached thread. Reentering this session ABI on the same thread is
 * refused before provider use. The driver receives no VM or owner handle.
 *
 * Supply caller-provisioned public verifier and explicit App audience.
 * Fixed labels are length-counted UTF-8 with zero padding after the length.
 * For signed transport supply null/zero secret and zero recipient, epoch
 * and credential ID. For encrypted, supply the caller's scoped 32-byte
 * root secret and independently provisioned recipient, nonzero epoch and
 * nonsecret credential ID. No credentials are loaded, logged or selected
 * by archive fields. This API makes no process memory zeroization promise.
 *
 * Non-null bootstrap is only for authoritative Fresh, with a matching
 * provisioned pin; null/zero is only for Enrolled, reread from the trusted
 * provider and reauthenticated. No preserved application RAM or durable
 * once-only dispatch on reopen. One entry per sequence in this owner.
 * Known refused operations report REFUSED with unchanged committed stamp;
 * unavailable/quarantined state ends the session without fallback.
 */
int32_t wang_embed_protected_session_v1(
    uint32_t version, size_t config_size, size_t provider_size, size_t slot_size,
    size_t action_size, size_t event_size, const WangProtectedConfigV1 *config,
    const WangProtectedProviderV1 *provider, const uint8_t *bootstrap, size_t bootstrap_len,
    const uint8_t *root_secret, size_t root_secret_len, WangProtectedDriveV1 drive, void *drive_user);

#ifdef __cplusplus
}
#endif
#endif
