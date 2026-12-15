/* Pure Win64 policy control. Copy the two exact static definitions from
 * runtime_types.c into a private scratch include as specified in validation.md.
 * No file dispatch, path resolution or OS functions are linked here. */
#include <stdint.h>
#include <string.h>

typedef int64_t slot_t;
static int t_sys_cap_read, t_sys_cap_write, t_sys_cap_delete;
static const char source[] = "source";
static const char target[] = "target";
static const char *kind, *message, *role;
static slot_t response;
static int errors;

static slot_t t_sys_err(const char *k, const char *m, const char *p) {
    ++errors;
    kind = k;
    message = m;
    role = p;
    return response;
}

#include <copy-guard-under-test.inc>

static int check(int read_grant, int write_grant, const char *expected_role,
                 const char *expected_message, slot_t error_slot) {
    t_sys_cap_read = read_grant;
    t_sys_cap_write = write_grant;
    errors = 0;
    kind = message = role = NULL;
    response = error_slot;
    slot_t err = -1;
    int allow = t_sys_copy_guard(source, target, &err);
    if (!expected_role) return allow == 1 && errors == 0 && err == -1;
    return allow == 0 && errors == 1 && err == error_slot && role == expected_role &&
           kind && !strcmp(kind, "PermissionDenied") &&
           message && !strcmp(message, expected_message);
}

int main(void) {
    const char *read_error = "read capability is revoked";
    const char *write_error = "write capability is revoked";
    if (!check(1, 1, NULL, NULL, 7)) return 1;
    if (!check(0, 1, source, read_error, 7)) return 2;
    if (!check(1, 0, target, write_error, 7)) return 3;
    if (!check(0, 0, source, read_error, 7)) return 4;
    /* A zero-valued stub return is not a simulated host allocation failure. */
    if (!check(0, 1, source, read_error, 0)) return 5;
    if (!check(1, 0, target, write_error, 0)) return 6;
    if (!check(0, 0, source, read_error, 0)) return 7;
    return 0;
}
