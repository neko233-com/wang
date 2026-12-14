/* Hosted frame services. No Wang heap or callbacks in the worker threads.
 * Keep a small status record after shutdown, just as ServerRegistry does. */
typedef struct PsServer PsServer;
typedef struct PsConn {
    struct PsConn *next;
    PsServer *server;
    int fd;
} PsConn;

struct PsServer {
    PsServer *next;
    int64_t id, active, failures;
    slot_t address;
    int listener, wake[2];
    int started, stopping, stopped, add;
    pthread_t acceptor;
    PsConn *connections;
};

static pthread_mutex_t ps_guard = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t ps_changed = PTHREAD_COND_INITIALIZER;
static PsServer *ps_list;
static int64_t ps_next;

static int ps_read_full(int fd, char *dst, size_t remaining) {
    while (remaining) {
        ssize_t n = pn_recv(fd, dst, remaining);
        if (n <= 0) return 0;
        dst += n;
        remaining -= (size_t)n;
    }
    return 1;
}

static void *ps_worker(void *arg) {
    PsConn *conn = arg;
    PsServer *s = conn->server;
    char header[4];
    while (ps_read_full(conn->fd, header, 4)) {
        size_t n = (size_t)rpc_load(header, 4);
        if (!n || n > RPC_MAX) break;
        char *payload = malloc(n);
        if (!payload) break;
        int ok = ps_read_full(conn->fd, payload, n);
        if (ok && s->add) {
            if (n < 16) n = 0;
            else {
                rpc_store(payload, rpc_load(payload, 8) + rpc_load(payload + 8, 8), 8);
                n = 8;
            }
            rpc_store(header, n, 4);
        }
        ok = ok && !pn_send_full(conn->fd, header, 4) && !pn_send_full(conn->fd, payload, n);
        free(payload);
        if (!ok) break;
    }
    pthread_mutex_lock(&ps_guard);
    PsConn **link = &s->connections;
    while (*link != conn) link = &(*link)->next;
    *link = conn->next;
    close(conn->fd);
    free(conn);
    if (!--s->active) pthread_cond_broadcast(&ps_changed);
    pthread_mutex_unlock(&ps_guard);
    return NULL;
}

static void ps_register(PsServer *s, int fd) {
    PsConn *c = malloc(sizeof(*c));
    int flags = fcntl(fd, F_GETFL);
    int ready = flags >= 0 && !fcntl(fd, F_SETFL, flags & ~O_NONBLOCK);
    int yes = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &yes, sizeof(yes));
    pthread_mutex_lock(&ps_guard);
    if (ready && c && !s->stopping) {
        *c = (PsConn){s->connections, s, fd};
        pthread_t thread;
        if (!pthread_create(&thread, NULL, ps_worker, c)) {
            pthread_detach(thread);
            s->connections = c;
            ++s->active;
            pthread_mutex_unlock(&ps_guard);
            return;
        }
    }
    if (!s->stopping) ++s->failures;
    pthread_mutex_unlock(&ps_guard);
    free(c);
    close(fd);
}

static void *ps_accept(void *arg) {
    PsServer *s = arg;
    struct pollfd fds[] = {{s->listener, POLLIN, 0}, {s->wake[0], POLLIN, 0}};
    for (;;) {
        int rc = poll(fds, 2, -1);
        if (rc < 0 && errno == EINTR) continue;
        if (rc < 0 || fds[1].revents || !(fds[0].revents & POLLIN)) break;
        int fd = pn_accept(s->listener);
        if (fd < 0) {
            if (errno == EAGAIN || errno == EWOULDBLOCK || errno == ECONNABORTED) continue;
            break;
        }
        ps_register(s, fd);
    }
    return NULL;
}

/* Closing the writer wakes poll without using a dummy client or waiting
 * for network activity. Both ends must be closed on exec. */
static int ps_pipe(int pair[2]) {
#if defined(__linux__)
    return pipe2(pair, O_CLOEXEC);
#else
    if (pipe(pair)) return -1;
    if (!fcntl(pair[0], F_SETFD, FD_CLOEXEC) && !fcntl(pair[1], F_SETFD, FD_CLOEXEC)) return 0;
    close(pair[0]);
    close(pair[1]);
    return -1;
#endif
}

static int64_t ps_bind(slot_t addr) {
    int fd = pn_open(addr, PX_LISTENER);
    if (fd < 0) return 0;
    int flags = fcntl(fd, F_GETFL);
    slot_t address = pn_address(fd, 0);
    if (!address || flags < 0 || fcntl(fd, F_SETFL, flags | O_NONBLOCK)) {
        close(fd);
        return pn_fail("server: cannot initialize listener");
    }
    PsServer *s = calloc(1, sizeof(*s));
    if (!s) { close(fd); return pn_fail("server: allocation failed"); }
    s->address = address;
    s->listener = fd;
    pthread_mutex_lock(&ps_guard);
    s->id = ++ps_next;
    s->next = ps_list;
    ps_list = s;
    pthread_mutex_unlock(&ps_guard);
    return s->id;
}

static int64_t ps_now_us(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (int64_t)t.tv_sec * 1000000 + t.tv_nsec / 1000;
}

/* Enter and leave with ps_guard held. Only the first caller tears down
 * the listener. Closing the connection while holding the list lock would
 * race a worker; shutdown interrupts its I/O and the worker owns close. */
static int64_t ps_stop(PsServer *s, int64_t ms) {
    int64_t start = ps_now_us();
    if (s->stopping) {
        while (!s->stopped) pthread_cond_wait(&ps_changed, &ps_guard);
        return ps_now_us() - start;
    }
    s->stopping = 1;
    pthread_mutex_unlock(&ps_guard);
    if (s->started) {
        close(s->wake[1]);
        pthread_join(s->acceptor, NULL);
        close(s->wake[0]);
    }
    close(s->listener);
    pthread_mutex_lock(&ps_guard);
    while (s->active && (ps_now_us() - start) / 1000 < ms) {
        pthread_mutex_unlock(&ps_guard);
        struct timespec tick = {0, 1000000};
        nanosleep(&tick, NULL);
        pthread_mutex_lock(&ps_guard);
    }
    for (PsConn *c = s->connections; c; c = c->next) shutdown(c->fd, SHUT_RDWR);
    while (s->active) pthread_cond_wait(&ps_changed, &ps_guard);
    s->stopped = 1;
    pthread_cond_broadcast(&ps_changed);
    return ps_now_us() - start;
}

slot_t wang_posix_server(int64_t op, slot_t a, slot_t b, slot_t unused) {
    (void)unused;
    if (op == 200) return ps_bind(a);
    pthread_mutex_lock(&ps_guard);
    PsServer *s = ps_list;
    while (s && s->id != a) s = s->next;
    slot_t value = 0;
    const char *error = NULL;
    if (!s) error = "unknown server handle %lld";
    else if (op == 203) value = s->active;
    else if (op == 204) value = s->address;
    else if (op == 205) value = s->failures;
    else if (op == 202) value = ps_stop(s, b);
    else if (op == 201) {
        TWangStr *mode = (TWangStr *)(intptr_t)b;
        if (s->started || s->stopping) error = "server %lld already started";
        else if (ps_pipe(s->wake)) error = "server %lld cannot create wake pipe";
        else {
            s->add = mode && mode->len == 3 && !memcmp(mode->data, "add", 3);
            if (pthread_create(&s->acceptor, NULL, ps_accept, s)) {
                close(s->wake[0]);
                close(s->wake[1]);
                error = "server %lld cannot start acceptor";
            } else s->started = 1;
        }
    } else error = "server %lld invalid operation";
    pthread_mutex_unlock(&ps_guard);
    return error ? pn_fail(error, (long long)a) : value;
}
