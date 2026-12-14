/* Windows x64 test-only ABI mismatch. Never creates or inspects an engine. */
#include "wang_embed.h"

static uint32_t init_count;

uint32_t wang_embed_abi_version(void) {
    return 2u;
}

WangEngine* wang_embed_init(const WangConfig* cfg) {
    (void)cfg;
    ++init_count;
    return NULL;
}

uint32_t wang_test_init_count(void) {
    return init_count;
}
