//! Private value traces only. Dependency for review, NOT linked or compiled:
//! WK1 1401631d59e0f1cd633e70bcb16a0682a106a23c, task_wk1_{types,api}.inc.
//! WkWork/activation are not ownership. WkBatch.notify covers N, not R.
//! These comparable labels model one serial owner after root transfer. No
//! pointers, handles, lock, allocation policy, callback or dispatch authority.
//! Epoch and publication/return events are trace inputs, not facts about a
//! running system. Model one notification label per member, not the physical
//! batch list. Unpinned does not run a destructor or recycle a task.
use super::super::{plan_serial_cases, ExprId, SerialCasePlan, CASES};
use super::Local;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Case {
    origin: [u8; 32],
    ordinal: usize,
    epoch: u64,
    start: ExprId,
}

// Index 0: the serial Unit owner; 1,2: its distinct int32 generations.
// This is an event label, not a transferable runtime permit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Member {
    case: Case,
    index: usize,
    site: Option<(ExprId, ExprId)>, // leaf producer and await
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Claim {
    member: Member,
    sequence: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Use {
    owner: Member,
    generation: Member,
    channel: (ExprId, ExprId), // fresh binding and captured local use
    send: (ExprId, ExprId, ExprId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Charge {
    Admitted,
    // Membership won, but capacity refused the physical frame. Both R and
    // N are still owed. No TaskOutcome or successful activation is invented.
    NoFrame,
}

struct Record {
    id: Member,
    charge: Charge,
    published: Option<Claim>,
    returned: bool,
    notified: bool,
    consumed: bool,
    used: bool,
}

impl Record {
    fn new(id: Member, charge: Charge) -> Self {
        Self {
            id, charge, published: None, returned: false, notified: false,
            consumed: false, used: false,
        }
    }

    fn membership_pin(&self) -> bool {
        !(self.returned && self.notified)
    }
}

struct Trace<'a> {
    plan: &'a SerialCasePlan,
    records: Vec<Record>, // retained history, at most owner + two leaves
    closing: bool,
    reservation: Option<Member>,
    observer: Option<Member>,
    in_flight: Option<Use>,
    owner_finished: bool,
}

impl<'a> Trace<'a> {
    fn begin(plan: &'a SerialCasePlan, epoch: u64) -> Self {
        assert_ne!(epoch, 0);
        let case = Case {
            epoch, origin: plan.origin, ordinal: plan.ordered[plan.owner].ordinal,
            start: plan.root.start,
        };
        let owner = Member { case, index: 0, site: None };
        Self {
            plan, records: vec![Record::new(owner, Charge::Admitted)],
            closing: false, reservation: None, observer: None, in_flight: None,
            owner_finished: false,
        }
    }

    fn owner(&self) -> Member {
        self.records[0].id
    }

    fn reserve(&mut self) -> Option<Member> {
        if self.closing || self.owner_finished || self.reservation.is_some()
            || self.in_flight.is_some()
        {
            return None;
        }
        let prior = self.records.last()?;
        if prior.id.index != 0 && (!prior.consumed || self.observer != Some(prior.id)) {
            return None;
        }
        let cut = self.plan.cuts.get(prior.id.index)?;
        let next = Member {
            case: self.owner().case, index: cut.pc.number(),
            site: Some((cut.ids[0], cut.ids[2])),
        };
        self.reservation = Some(next);
        Some(next)
    }

    // The only handover. Losing to Closing leaves the original observer and
    // reservation intact until the caller rolls back and disposes them.
    fn bind(&mut self, next: Member, charge: Charge) -> bool {
        if self.closing || self.reservation != Some(next) {
            return false;
        }
        self.records.push(Record::new(next, charge));
        self.observer = Some(next);
        self.reservation = None;
        true
    }

    fn rollback(&mut self, next: Member) -> bool {
        if self.reservation != Some(next) {
            return false;
        }
        self.reservation = None;
        self.closing = true; // no retry or replacement in this trace
        true
    }

    // Input event from the unique terminal publisher. The model never
    // computes a result. Parent publication waits for terminal children,
    // not for their independently dispatched notification acknowledgements.
    fn publish(&mut self, id: Member) -> Option<Claim> {
        if id.index == 0 && (!self.owner_finished
            || self.records[1..].iter().any(|r| r.published.is_none()))
        {
            return None;
        }
        let sequence = self.records.iter().filter(|r| r.published.is_some()).count() + 1;
        let r = self.records.get_mut(id.index)?;
        if id != r.id || r.published.is_some() {
            return None;
        }
        let claim = Claim { member: id, sequence };
        r.published = Some(claim); // scheduler pin retires with publication
        Some(claim)
    }

    fn acknowledge(&mut self, claim: Claim) -> bool {
        let Some(r) = self.records.get_mut(claim.member.index) else { return false };
        if r.published != Some(claim) || r.notified {
            return false;
        }
        r.notified = true;
        true
    }

    fn disposition(&mut self, id: Member, charge: Charge) -> bool {
        let Some(r) = self.records.get_mut(id.index) else { return false };
        let finished = if id.index == 0 { self.owner_finished } else { r.published.is_some() };
        if r.id != id || r.returned || charge != r.charge || !finished {
            return false;
        }
        r.returned = true;
        true
    }

    fn consume(&mut self, id: Member) -> bool {
        if self.closing || self.observer != Some(id) {
            return false;
        }
        let r = &mut self.records[id.index];
        if r.consumed || r.published.is_none() {
            return false;
        }
        r.consumed = true; // logical consumption does NOT release the observer
        true
    }

    // This trace selects at most one lexical send in each of the fixture's
    // two segments. It does not infer which branch was taken from an ID.
    fn take_use(&mut self, owner: Member, generation: Member, call: ExprId) -> Option<Use> {
        if self.closing || self.owner() != owner || self.observer != Some(generation)
            || self.in_flight.is_some() || self.reservation.is_some()
        {
            return None;
        }
        let r = &mut self.records[generation.index];
        if !r.consumed || r.used {
            return None;
        }
        let s = self.plan.borrow.sends.iter()
            .find(|s| s.pc.number() == generation.index && s.call == call)?;
        let event = Use {
            owner, generation, channel: (self.plan.root.create, self.plan.root.borrow),
            send: (s.call, s.receiver, s.argument),
        };
        r.used = true;
        self.in_flight = Some(event);
        Some(event)
    }

    fn give_back(&mut self, event: Use) -> bool {
        if self.in_flight != Some(event) {
            return false;
        }
        self.in_flight = None;
        true
    }

    fn finish_owner(&mut self) -> bool {
        if self.owner_finished || self.in_flight.is_some() || self.reservation.is_some()
            || (!self.closing && (self.records.len() != 3 || !self.records[2].consumed))
        {
            return false;
        }
        self.owner_finished = true;
        self.observer = None;
        true
    }

    fn leaf_unpinned(&self, id: Member) -> bool {
        id.index != 0 && self.records.get(id.index).is_some_and(|r| {
            r.id == id && r.published.is_some() && self.observer != Some(id)
                && !r.membership_pin()
        })
    }

    fn quiet(&self) -> bool {
        self.owner_finished && self.in_flight.is_none() && self.reservation.is_none()
            && self.observer.is_none() && self.records.iter().all(|r| !r.membership_pin())
    }
}

// A/B is the only source of selectors. No container or program is run.
fn plan(label: &str) -> SerialCasePlan {
    let local = Local::new(label);
    plan_serial_cases(&local.file(), None, CASES).unwrap()
}

#[test]
#[ignore = "private value decisions only; requires WANG_P01_TYPED_ASYNC=1"]
fn serial_case_sidecar_independent_pins_and_dispositions() {
    let p = plan("pins");
    serial_pair(&p, 1, Charge::Admitted, Charge::NoFrame);
    serial_pair(&p, 2, Charge::NoFrame, Charge::Admitted);
}

fn serial_pair(p: &SerialCasePlan, epoch: u64, charge: Charge, wrong_charge: Charge) {
    let mut t = Trace::begin(p, epoch);
    let owner = t.owner();
    let first = t.reserve().unwrap();
    assert!(t.bind(first, Charge::Admitted));
    assert!(!t.consume(first));
    let a = t.publish(first).unwrap();
    assert!(t.disposition(first, Charge::Admitted)); // R before N
    assert!(t.consume(first));
    assert!(!t.consume(first));
    let b = t.take_use(owner, first, p.borrow.sends[0].call).unwrap();
    assert!(t.reserve().is_none());
    assert!(t.give_back(b));

    let second = t.reserve().unwrap();
    assert_eq!(t.observer, Some(first));
    assert!(!t.bind(first, Charge::Admitted));
    assert!(t.bind(second, charge));
    assert_eq!(t.observer, Some(second));
    assert!(!t.leaf_unpinned(first)); // observer gone but N still outstanding
    let c = t.publish(second).unwrap();
    assert!(!t.disposition(second, wrong_charge));
    assert!(t.acknowledge(c)); // N before R, before first leaf's N
    assert!(!t.acknowledge(c));
    assert!(t.disposition(second, charge));
    assert!(!t.leaf_unpinned(second)); // membership gone but still observed
    assert!(t.consume(second));
    let call = p.borrow.sends[1].call;
    assert!(t.take_use(owner, first, call).is_none());
    assert!(t.take_use(second, second, call).is_none()); // leaf cannot borrow
    assert!(t.take_use(owner, second, p.borrow.sends[0].call).is_none());
    let use2 = t.take_use(owner, second, call).unwrap();
    assert!(!t.give_back(b));
    assert!(t.give_back(use2));
    assert!(t.finish_owner());
    assert!(t.leaf_unpinned(second));
    let root = t.publish(owner).unwrap();
    assert!(t.acknowledge(root));
    assert!(t.disposition(owner, Charge::Admitted));
    assert!(!t.quiet());
    assert!(t.acknowledge(a));
    assert!(t.leaf_unpinned(first) && t.quiet());
    assert!(!t.disposition(first, Charge::Admitted));
}

#[test]
#[ignore = "private value decisions only; requires WANG_P01_TYPED_ASYNC=1"]
fn serial_case_sidecar_close_preserves_only_the_outstanding_use() {
    let p = plan("borrow");
    let mut previous = None;
    for epoch in [8, 9] {
        let mut t = Trace::begin(&p, epoch);
        let owner = t.owner();
        let first = t.reserve().unwrap();
        assert!(t.bind(first, Charge::Admitted));
        let claim = t.publish(first).unwrap();
        assert!(t.consume(first));
        let call = p.borrow.sends[0].call;
        let event = t.take_use(owner, first, call).unwrap();
        t.closing = true;
        assert!(!t.quiet() && !t.finish_owner());
        if let Some((old_claim, old_event)) = previous {
            assert!(!t.acknowledge(old_claim));
            assert!(!t.give_back(old_event));
        }
        assert!(t.acknowledge(claim));
        assert!(t.disposition(first, Charge::Admitted));
        assert!(!t.disposition(owner, Charge::Admitted));
        assert!(!t.leaf_unpinned(first));
        assert!(t.give_back(event));
        assert!(!t.give_back(event));
        assert!(t.take_use(owner, first, call).is_none());
        assert!(t.reserve().is_none());
        assert!(t.finish_owner());
        assert!(t.leaf_unpinned(first));
        let root = t.publish(owner).unwrap();
        assert!(t.disposition(owner, Charge::Admitted));
        assert!(t.acknowledge(root) && t.quiet());
        previous = Some((claim, event));
    }
}

#[test]
#[ignore = "private value decisions only; requires WANG_P01_TYPED_ASYNC=1"]
fn serial_case_sidecar_close_before_bind_or_terminal() {
    let p = plan("closing");

    // Losing a pre-transfer reservation adds neither a member nor R/N.
    let mut t = Trace::begin(&p, 3);
    let first = t.reserve().unwrap();
    assert!(t.bind(first, Charge::Admitted));
    let claim = t.publish(first).unwrap();
    assert!(t.acknowledge(claim));
    assert!(t.disposition(first, Charge::Admitted));
    assert!(t.consume(first));
    let second = t.reserve().unwrap();
    t.closing = true;
    assert!(!t.bind(second, Charge::Admitted));
    assert!(!t.finish_owner());
    assert!(!t.rollback(first));
    assert!(t.rollback(second));
    assert!(!t.rollback(second));
    assert!(t.publish(second).is_none());
    assert!(!t.leaf_unpinned(first));
    assert!(t.finish_owner() && t.leaf_unpinned(first));
    let owner = t.owner();
    let root = t.publish(owner).unwrap();
    assert!(t.acknowledge(root));
    assert!(t.disposition(owner, Charge::Admitted) && t.quiet());

    // Closing a waiting parent may return its physical charge before its
    // child publishes. No observer remains; scheduler and membership do.
    let mut t = Trace::begin(&p, 4);
    let owner = t.owner();
    let first = t.reserve().unwrap();
    assert!(t.bind(first, Charge::Admitted));
    t.closing = true;
    assert!(t.finish_owner());
    assert!(t.disposition(owner, Charge::Admitted));
    assert!(t.publish(owner).is_none());
    assert!(!t.leaf_unpinned(first));
    let claim = t.publish(first).unwrap();
    let root = t.publish(owner).unwrap();
    assert!(t.acknowledge(root));
    assert!(t.acknowledge(claim));
    assert!(!t.quiet());
    assert!(t.disposition(first, Charge::Admitted));
    assert!(t.leaf_unpinned(first) && t.quiet());
}
