/* Future link-only fixture source: the controller supplies two tiny ordinary
 * server archives with public Tick, hot count=10, and increments 1 and 10.
 * No filesystem IO, process launch, raw VM values or side threads here. */
#include "../../../../examples/host/wang_host_session.h"

int wang_host_session_c_smoke(const uint8_t *first, size_t first_len,
                              const uint8_t *second, size_t second_len)
{
    const uint8_t entry[] = {'T', 'i', 'c', 'k'};
    const uint8_t invalid_archive[] = {0};
    wang_host_session token = 0;
    int32_t value = -99;
    int result = 1;
    if (wang_host_session_abi_version() != 1 ||
        wang_host_session_create(invalid_archive, sizeof invalid_archive,
                                 entry, sizeof entry, &token) != WANG_HOST_SESSION_REJECTED ||
        token != 0 ||
        wang_host_session_create(first, first_len, entry, sizeof entry, &token) != WANG_HOST_SESSION_OK)
        return 1;
    if (wang_host_session_tick(token, &value) != WANG_HOST_SESSION_OK || value != 11 ||
        wang_host_session_apply(token, invalid_archive, sizeof invalid_archive) != WANG_HOST_SESSION_REJECTED ||
        wang_host_session_apply(token, first, first_len) != WANG_HOST_SESSION_UNCHANGED ||
        wang_host_session_tick(token, &value) != WANG_HOST_SESSION_OK || value != 12 ||
        wang_host_session_apply(token, second, second_len) != WANG_HOST_SESSION_COMMITTED ||
        wang_host_session_tick(token, &value) != WANG_HOST_SESSION_OK || value != 22)
        goto finish;
    result = 0;
finish:
    if (wang_host_session_drop(token) != WANG_HOST_SESSION_OK)
        return 2;
    value = -99;
    if (wang_host_session_tick(token, &value) != WANG_HOST_SESSION_UNAVAILABLE || value != -99)
        return 3;
    return result;
}
