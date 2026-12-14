/* Private monotonic deadline links. The owning runtime gate serializes each
 * insertion/removal; unlinking transfers its sole completion/cancel claim.
 * The queue allocates nothing and has no access to Task/runtime callbacks. */
typedef struct WangDeadline {
    unsigned long long due_ms;
    struct WangDeadline *next;
} WangDeadline;

static int wang_deadline_push(WangDeadline **head, WangDeadline *entry) {
    WangDeadline **link = head;
    while (*link != 0 && (*link)->due_ms <= entry->due_ms) link = &(*link)->next;
    entry->next = *link;
    *link = entry;
    return link == head;
}

static WangDeadline *wang_deadline_unlink(WangDeadline **link) {
    WangDeadline *entry = *link;
    if (entry != 0) {
        *link = entry->next;
        entry->next = 0;
    }
    return entry;
}

static WangDeadline *wang_deadline_pop_due(WangDeadline **head, unsigned long long now) {
    return *head != 0 && (*head)->due_ms <= now ? wang_deadline_unlink(head) : 0;
}
