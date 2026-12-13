/* Process services that do not need a filesystem capability. Changing the
 * current directory is handled by the sandboxed filesystem dispatcher. */
extern char **environ;

static slot_t px_string(const char *s) {
    return t_sys_str(s, (int64_t)strlen(s));
}

slot_t wang_posix_os(int64_t op, slot_t a, slot_t b, slot_t c) {
    (void)c;
    TWangStr *str = (TWangStr *)(intptr_t)a;
    switch (op) {
        case T_SYS_OS_ENV: {
            if (!str || memchr(str->data, 0, str->len)) return t_sys_err("InvalidPath", "invalid variable name", "");
            const char *v = getenv(str->data);
            return t_sys_ok(px_string(v ? v : ""));
        }
        case T_SYS_OS_ENV_ALL: {
            slot_t list = wang_list_new();
            for (char **item = environ; item && *item; ++item) {
                const char *eq = strchr(*item, '=');
                if (!eq || eq == *item) continue;
                t_env_push_pair(list, t_sys_str(*item, (int64_t)(eq - *item)), px_string(eq + 1));
            }
            return t_sys_ok(list);
        }
        case T_SYS_OS_ARGS: return t_sys_ok(wang_os_args());
        case T_SYS_OS_CWD: {
            char *cwd = getcwd(NULL, 0);
            if (!cwd) return t_sys_err("IoError", "cannot read working directory", "");
            slot_t result = t_sys_ok(px_string(cwd));
            free(cwd);
            return result;
        }
        case T_SYS_OS_NOW_MS: case T_SYS_OS_MONOTONIC_MS: {
            struct timespec now;
            clockid_t clock = op == T_SYS_OS_NOW_MS ? CLOCK_REALTIME : CLOCK_MONOTONIC;
            if (clock_gettime(clock, &now) != 0) return t_sys_err("IoError", "cannot read clock", "");
            return t_sys_ok(t_json_int((int64_t)now.tv_sec * 1000 + now.tv_nsec / 1000000));
        }
        case T_SYS_OS_PLATFORM:
#if defined(__APPLE__)
            return t_sys_ok(px_string("macos"));
#elif defined(__linux__)
            return t_sys_ok(px_string("linux"));
#else
            return t_sys_err("Unsupported", "unknown operating system", "");
#endif
        case T_SYS_OS_LOCALE: {
            const char *locale = getenv("LC_ALL");
            if (!locale) locale = getenv("LC_MESSAGES");
            if (!locale) locale = getenv("LANG");
            return t_sys_ok(px_string(locale ? locale : "C"));
        }
        case T_SYS_OS_STDIO_WRITE: {
            TWangStr *data = (TWangStr *)(intptr_t)b;
            FILE *stream = str && !strcmp(str->data, "stderr") ? stderr : stdout;
            if (data && (fwrite(data->data, 1, data->len, stream) != data->len || fflush(stream)))
                return t_sys_err("IoError", "cannot write to stream", "");
            return t_sys_ok(0);
        }
        case T_SYS_OS_EXIT: exit((int)a);
        default: return t_sys_err("Unsupported", "unknown process operation", "");
    }
}
