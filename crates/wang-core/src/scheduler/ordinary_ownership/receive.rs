//! The ledger half of a checked ordinary receive. Channel and (when needed)
//! receiving TaskSlot state are acquired first; this module acquires neither.

use std::sync::{Arc, MutexGuard, Weak};

use super::{closing::Wake, BodyReceipt, Dispatch, FrameHandoffTail, Ledger, Route, State};
#[cfg(test)]
use super::Event;
use crate::builtins::ordinary_receive::Registration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Claim {
    Value,
    Closed,
    Invalid,
    Cancelled,
    Rejected,
}

pub(crate) struct ReceiveLease {
    ledger: Arc<Ledger>,
    id: i64,
}

impl BodyReceipt {
    pub(in crate::scheduler) fn receive_lease(&self) -> ReceiveLease {
        ReceiveLease { ledger: self.ledger.clone(), id: self.id }
    }
}

impl ReceiveLease {
    #[cfg(test)]
    pub(crate) fn pause_check(&self) {
        let fence = self.ledger.0.lock().expect("ordinary ownership ledger").handoff_probe.take();
        if let Some(fence) = fence {
            if fence.arrived.send(self.id).is_ok() {
                let _ = fence.proceed.recv_timeout(std::time::Duration::from_secs(5));
            }
        }
    }

    pub(crate) fn lock(&self) -> ReceiveGate<'_> {
        ReceiveGate {
            lease: self,
            state: self.ledger.0.lock().expect("ordinary ownership ledger"),
        }
    }
}

pub(crate) struct ReceiveGate<'a> {
    lease: &'a ReceiveLease,
    state: MutexGuard<'a, State>,
}

impl ReceiveGate<'_> {
    pub(crate) fn closing(&self) -> bool {
        self.state.closing
    }

    pub(crate) fn arm(&mut self, wake: Weak<Registration>) {
        assert!(!self.closing());
        let id = self.lease.id;
        let row = self.state.live.get_mut(&id).expect("ordinary receive owner");
        assert_eq!((row.route, row.dispatch), (Route::Ordinary, Dispatch::Running));
        assert!(!row.body_retired && row.terminal.is_none() && row.wake.is_none());
        row.dispatch = Dispatch::ReceiveArmed(0);
        row.wake = Some(Wake::Receive(wake));
        #[cfg(test)]
        self.state.record(Event::ReceiveArmed(id, 0));
    }

    pub(crate) fn queue(&mut self, epoch: u64) -> Option<FrameHandoffTail> {
        if self.closing() {
            return None;
        }
        let id = self.lease.id;
        let row = self.state.live.get_mut(&id).expect("armed ordinary receive");
        assert_eq!((row.route, row.dispatch), (Route::Ordinary, Dispatch::ReceiveArmed(epoch)));
        row.dispatch = Dispatch::ReceiveQueued(epoch);
        let tail = self.tail();
        #[cfg(test)]
        self.state.record(Event::ReceiveQueued(id, epoch));
        Some(tail)
    }

    pub(crate) fn rearm(&mut self, epoch: u64, next: u64) {
        let id = self.lease.id;
        let row = self.state.live.get_mut(&id).expect("queued ordinary receive");
        assert_eq!((row.route, row.dispatch), (Route::Ordinary, Dispatch::ReceiveQueued(epoch)));
        row.dispatch = Dispatch::ReceiveArmed(next);
        #[cfg(test)]
        self.state.record(Event::ReceiveArmed(id, next));
    }

    pub(crate) fn claim(&mut self, epoch: u64, _claim: Claim) -> (FrameHandoffTail, Weak<Registration>) {
        let id = self.lease.id;
        let row = self.state.live.get_mut(&id).expect("claimable ordinary receive");
        assert_eq!(row.route, Route::Ordinary);
        assert!(matches!(row.dispatch, Dispatch::ReceiveArmed(n) | Dispatch::ReceiveQueued(n) if n == epoch));
        row.dispatch = Dispatch::Running;
        let Some(Wake::Receive(wake)) = row.wake.take() else { unreachable!("receive wake locator") };
        let tail = self.tail();
        #[cfg(test)]
        self.state.record(Event::ReceiveClaimed(id, epoch, _claim));
        (tail, wake)
    }

    fn tail(&mut self) -> FrameHandoffTail {
        let row = self.state.live.get_mut(&self.lease.id).expect("ordinary receive handoff");
        row.handoff_tails = row.handoff_tails.checked_add(1).expect("bounded receive handoff");
        FrameHandoffTail {
            ledger: self.lease.ledger.clone(),
            id: self.lease.id,
            #[cfg(test)]
            fence: None,
        }
    }
}
