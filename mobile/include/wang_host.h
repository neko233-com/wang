#ifndef WANG_HOST_H
#define WANG_HOST_H

#ifdef __cplusplus
extern "C" {
#endif

/* ABI 1: install and run a platform-tagged .wanglib. */
int wang_host_run(const char *archive_path);

/* ABI 1: install, run, and watch the archive for whole-module replacement. */
int wang_host_run_watch(const char *archive_path);

/* Must be 1; callers should reject a mismatch before loading an archive. */
unsigned int wang_host_abi_version(void);

#ifdef __cplusplus
}
#endif

#endif
