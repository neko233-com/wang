/* Direct POSIX process launch. Keep argv separate, leave the parent's cwd
 * alone and read both streams fairly even when one exceeds its size limit. */
#include <poll.h>
#include <spawn.h>
#include <sys/wait.h>

static int px_pipe(int pair[2]) {
    /* ps_pipe uses pipe2 on Linux and pipe + F_SETFD on Darwin. Publish
     * the descriptors only on success: it closes both on setup failure. */
    int fresh[2];
    if (ps_pipe(fresh)) return errno;
    pair[0] = fresh[0];
    pair[1] = fresh[1];
    for (int i = 0; i < 2; ++i) {
        if (pair[i] > STDERR_FILENO) continue;
        int fd = fcntl(pair[i], F_DUPFD_CLOEXEC, STDERR_FILENO + 1);
        if (fd < 0) return errno;
        close(pair[i]);
        pair[i] = fd;
    }
    return 0;
}

static int px_capture(int pipes[2][2], TStrBuf buf[2]) {
    struct pollfd fds[2] = {{pipes[0][0], POLLIN, 0}, {pipes[1][0], POLLIN, 0}};
    int error = 0;
    while (fds[0].fd >= 0 || fds[1].fd >= 0) {
        if (poll(fds, 2, -1) < 0) {
            if (errno == EINTR) continue;
            return errno;
        }
        for (int i = 0; i < 2; ++i) {
            if (!fds[i].revents) continue;
            char block[8192];
            ssize_t n = read(fds[i].fd, block, sizeof(block));
            if (n < 0 && errno == EINTR) continue;
            if (n < 0) return errno;
            if (!n) { fds[i].fd = -1; continue; }
            if (buf[i].len + n > 16 * 1024 * 1024) error = EFBIG;
            if (!error) t_buf_puts(&buf[i], block, n);
        }
    }
    return error;
}

#if defined(__APPLE__)
slot_t wang_darwin_exec(int64_t op, slot_t a, slot_t b, slot_t c) {
#else
slot_t wang_linux_exec(int64_t op, slot_t a, slot_t b, slot_t c) {
#endif
    (void)op;
    const char *program = px_text(a), *cwd = px_text(c);
    int64_t count = wang_list_len(b);
    int err = EINVAL, status = 0;
    int pipes[2][2] = {{-1, -1}, {-1, -1}};
    TStrBuf buf[2] = {0};
    pid_t child = -1;
    posix_spawn_file_actions_t actions;
    char **argv = NULL;
    if (!program || !*program || !cwd || count < 0 || (uint64_t)count > SIZE_MAX / sizeof(char *) - 2)
        goto done;
    argv = calloc((size_t)count + 2, sizeof(char *));
    if (!argv) { err = ENOMEM; goto done; }
    argv[0] = (char *)program;
    for (int64_t i = 0; i < count; ++i) {
        argv[i + 1] = (char *)px_text(wang_list_get(b, i));
        if (!argv[i + 1]) goto done;
    }
    err = posix_spawn_file_actions_init(&actions);
    if (err) goto done;
    err = posix_spawn_file_actions_addopen(&actions, STDIN_FILENO, "/dev/null", O_RDONLY, 0);
    if (!err && *cwd) {
#if defined(__APPLE__)
        if (__builtin_available(macOS 10.15, *))
            err = posix_spawn_file_actions_addchdir_np(&actions, cwd);
        else
            err = ENOTSUP;
#else
        err = posix_spawn_file_actions_addchdir_np(&actions, cwd);
#endif
    }
    for (int i = 0; i < 2 && !err; ++i) {
        err = px_pipe(pipes[i]);
        if (!err) err = posix_spawn_file_actions_adddup2(&actions, pipes[i][1], i + 1);
    }
#if defined(__APPLE__)
    /* No pipe2 on Darwin: concurrent spawns must not inherit pipe ends
     * between pipe() and F_SETFD, or a reader can wait forever for EOF. */
    if (!err) {
        posix_spawnattr_t attr;
        err = posix_spawnattr_init(&attr);
        if (!err) {
            err = posix_spawnattr_setflags(&attr, POSIX_SPAWN_CLOEXEC_DEFAULT);
            if (!err) err = posix_spawnp(&child, program, &actions, &attr, argv, environ);
            posix_spawnattr_destroy(&attr);
        }
    }
#else
    if (!err) err = posix_spawnp(&child, program, &actions, NULL, argv, environ);
#endif
    posix_spawn_file_actions_destroy(&actions);
    if (!err) {
        for (int i = 0; i < 2; ++i) {
            close(pipes[i][1]);
            pipes[i][1] = -1;
        }
        err = px_capture(pipes, buf);
    } else child = -1;
done:
    free(argv);
    for (int i = 0; i < 2; ++i)
        for (int j = 0; j < 2; ++j)
            if (pipes[i][j] >= 0) close(pipes[i][j]);
    if (child > 0) {
        while (waitpid(child, &status, 0) < 0) {
            if (errno == EINTR) continue;
            err = errno;
            break;
        }
    }
    slot_t result = err ? t_exec_result(-1, px_string(""), px_string(strerror(err))) :
        t_exec_result(WIFEXITED(status) ? WEXITSTATUS(status) : -1, t_utf8_lossy(buf[0]), t_utf8_lossy(buf[1]));
    free(buf[0].d);
    free(buf[1].d);
    return result;
}
