/*
 * wang_embed.h — stable C ABI for embedding the Wang interpreter.
 *
 * ABI version: WANG_EMBED_ABI_VERSION. Bump on incompatible layout changes.
 * Strings cross the boundary as pointer + length; NUL termination is not
 * required. Returned strings are owned by the engine and stay valid until the
 * next call on the same engine handle.
 *
 * Generated alongside crates/wang-embed. Keep this file in sync with
 * src/abi.rs.
 */
#ifndef WANG_EMBED_H
#define WANG_EMBED_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

#define WANG_EMBED_ABI_VERSION 1

typedef struct WangEngine WangEngine;

/* Status codes returned by every entry point. */
typedef enum {
    WANG_OK = 0,
    WANG_ERR_NULL = 1,
    WANG_ERR_INVALID = 2,
    WANG_ERR_COMPILE = 3,
    WANG_ERR_RUNTIME = 4,
    WANG_ERR_NO_FUNCTION = 5,
    WANG_ERR_UNSUPPORTED_VALUE = 6,
    WANG_ERR_BLOCKING = 7,
    WANG_ERR_UNKNOWN = 8
} wang_status_t;

typedef enum {
    WANG_KIND_VOID = 0,
    WANG_KIND_BOOL = 1,
    WANG_KIND_INT = 2,
    WANG_KIND_UINT = 3,
    WANG_KIND_FLOAT = 4,
    WANG_KIND_STR = 5,
    WANG_KIND_ARRAY = 6,
    WANG_KIND_OBJ = 7,
    WANG_KIND_UNSUPPORTED = 8
} wang_value_kind_t;

typedef struct {
    int32_t kind;
    int64_t i;
    uint64_t u;
    double f;
    const char* s;
    size_t s_len;
} WangValue;

typedef struct {
    int32_t code;
    const char* module;
    size_t module_len;
    const char* path;
    size_t path_len;
    const char* message;
    size_t message_len;
} WangError;

/*
 * Host-defined native function bound to a Wang `extern fn` declaration.
 * Fill `out` and return WANG_OK; any other code fails the extern call.
 */
typedef int32_t (*WangHostFn)(void* user, const WangValue* args, size_t argc, WangValue* out);

/* Diagnostic callback fired on compile / runtime / binding failures. */
typedef void (*WangErrorCb)(void* user, const WangError* err);

typedef struct {
    const char* sandbox_root;
    size_t sandbox_root_len;
    const char* const* allowed_modules;
    size_t allowed_count;
    int32_t single_thread;
    WangErrorCb error_cb;
    void* error_user;
} WangConfig;

/* ABI version. */
uint32_t wang_embed_abi_version(void);

/* Construct an isolated engine. Returns NULL on an invalid config. */
WangEngine* wang_embed_init(const WangConfig* cfg);

/* Destroy the engine and release every interpreter-owned resource. */
void wang_embed_shutdown(WangEngine* engine);

/* Compile and run an in-memory source string; `out` receives `main`'s value. */
int32_t wang_embed_eval(WangEngine* engine, const char* src, size_t src_len, WangValue* out);

/* Load a .wanglib byte image as the initial program. */
int32_t wang_embed_load_bytecode(WangEngine* engine, const uint8_t* buf, size_t len);

/*
 * Call a module-level function. `module` may be NULL / empty for the entry
 * module. `args` may be NULL when `argc == 0`.
 */
int32_t wang_embed_call(WangEngine* engine,
                       const char* module, size_t module_len,
                       const char* func, size_t func_len,
                       const WangValue* args, size_t argc,
                       WangValue* out);

/* Bind a native callback to an `extern fn` name. */
int32_t wang_embed_register_host_fn(WangEngine* engine,
                                    const char* name, size_t name_len,
                                    WangHostFn fn, void* user);

/* Hot-swap a .wanglib image. Failure keeps the previous program serving. */
int32_t wang_embed_hot_reload(WangEngine* engine, const uint8_t* buf, size_t len);

/* Replace the diagnostic callback. */
void wang_embed_set_error_cb(WangEngine* engine, WangErrorCb cb, void* user);

#ifdef __cplusplus
}
#endif

#endif /* WANG_EMBED_H */
