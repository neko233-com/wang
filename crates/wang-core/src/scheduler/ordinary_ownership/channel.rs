//! Serializes a known-ready ordinary channel transfer against root close.
//! Callers hold the given ChannelSlot lock first. No ledger holder may acquire
//! a channel lock, and neither lock may cross a wait, notification or VM call
//! here.

use std::sync::MutexGuard;

use crate::builtins::TaskCancellation;

use super::{Authority, Dispatch, Route, State};

/// Keep the ledger locked until the single ready queue operation is done.
/// This is only a guard: it never publishes work, waits or calls back.
pub(crate) struct ChannelDeliveryGuard<'a> {
    _state: MutexGuard<'a, State>,
}

impl Authority {
    pub(crate) fn channel_delivery(
        &self, id: i64, cancel: &TaskCancellation,
    ) -> Result<Option<ChannelDeliveryGuard<'_>>, ()> {
        if !self.owns_worker_scope_signal(id, cancel) {
            return Ok(None);
        }
        let state = self.ledger.0.lock().expect("ordinary ownership ledger");
        // A ready operation may have crossed its last statement checkpoint
        // before task/token cancellation. Observe that signal before the
        // queue mutation, alongside the root close and liveness checks.
        if state.closing || cancel.is_cancelled() || !state.live.get(&id).is_some_and(|row| {
            row.route == Route::Ordinary && row.dispatch == Dispatch::Running
                && !row.body_retired && row.terminal.is_none()
        }) {
            return Err(());
        }
        // The close flag and state.closing are published under this same
        // mutex. The caller drops the guard before notifying the slot.
        Ok(Some(ChannelDeliveryGuard { _state: state }))
    }
}

#[cfg(test)]
mod probe {
    use std::sync::atomic::Ordering;
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::time::Duration;

    use super::super::Ledger;
    use super::{Authority, TaskCancellation};

    const FENCE_LIMIT: Duration = Duration::from_secs(5);

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(crate) enum BlockingChannelWait {
        Send,
        Receive,
        SendGrowth,
        // These fences pause only an already-ready nonblocking call.
        TrySend,
        TryReceive,
        Close,
    }

    pub(crate) struct ChannelWaitProbe {
        pub(crate) entered: Receiver<i64>,
        pub(crate) release: Sender<()>,
        pub(crate) resumed: Receiver<()>,
    }

    pub(crate) struct ChannelWaitFence {
        channel: i64,
        operation: BlockingChannelWait,
        entered: Sender<i64>,
        resume: Receiver<()>,
        resumed: Sender<()>,
    }

    impl Ledger {
        pub(crate) fn observe_channel_wait(
            &self, channel: i64, operation: BlockingChannelWait,
        ) -> ChannelWaitProbe {
            let mut state = self.0.lock().expect("ordinary ownership ledger");
            assert!(state.channel_wait_probe.is_none());
            let (arrived, entered) = mpsc::channel();
            let (release, resume) = mpsc::channel();
            let (ack, resumed) = mpsc::channel();
            state.channel_wait_probe = Some(ChannelWaitFence {
                channel, operation, entered: arrived, resume, resumed: ack,
            });
            ChannelWaitProbe { entered, release, resumed }
        }

        pub(crate) fn close_published(&self) -> bool {
            self.2.load(Ordering::SeqCst)
        }
    }

    impl Authority {
        pub(crate) fn take_channel_wait_fence(
            &self, id: i64, cancel: &TaskCancellation, channel: i64, operation: BlockingChannelWait,
        ) -> Option<ChannelWaitFence> {
            if !self.owns_worker_scope_signal(id, cancel) {
                return None;
            }
            let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
            if state.channel_wait_probe.as_ref().is_some_and(|probe| {
                probe.channel == channel && probe.operation == operation
            }) {
                state.channel_wait_probe.take()
            } else {
                None
            }
        }
    }

    impl ChannelWaitFence {
        pub(crate) fn pause(self, id: i64) {
            // This takes place with both channel and ledger mutexes released.
            // Timeout/disconnect is a fixture escape, never an observation of
            // a resumed fence: only the real release gets the ack.
            if self.entered.send(id).is_ok() && self.resume.recv_timeout(FENCE_LIMIT).is_ok() {
                let _ = self.resumed.send(());
            }
        }
    }
}

#[cfg(test)]
pub(crate) use probe::{BlockingChannelWait, ChannelWaitFence, ChannelWaitProbe};
