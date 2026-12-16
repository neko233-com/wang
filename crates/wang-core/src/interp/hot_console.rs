//! Console publication for a single provisional preserving load.

use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};

use super::{PublicationPhase, RuntimeError, Vm};
use crate::{host::Host, source::Span};

const MAX_WRITES: usize = 1_024;
const MAX_BYTES: usize = 1 << 20;

#[derive(Default)]
pub(super) struct CandidateConsole {
    writes: Vec<(bool, String)>,
    bytes: usize,
}

pub(super) type CandidateConsoleRef = Weak<RefCell<CandidateConsole>>;

impl CandidateConsole {
    pub(super) fn begin() -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self::default()))
    }

    fn push(
        &mut self,
        text: String,
        stderr: bool,
        module: usize,
        span: Span,
    ) -> Result<(), RuntimeError> {
        let total = self.bytes.checked_add(text.len());
        let Some(total) =
            total.filter(|bytes| self.writes.len() < MAX_WRITES && *bytes <= MAX_BYTES)
        else {
            return Err(RuntimeError::new(
                module,
                span,
                "hot initializer console output exceeds 1024 writes or 1 MiB; print after installation",
            )
            .with_code("E_HOT_RELOAD_OUTPUT_LIMIT"));
        };
        self.writes.push((stderr, text));
        self.bytes = total;
        Ok(())
    }

    pub(super) fn publish(self, host: &mut impl Host) {
        for (stderr, text) in self.writes {
            if stderr {
                host.eprint(&text);
            } else {
                host.print(&text);
            }
        }
    }
}

impl<H: Host> Vm<H> {
    pub(crate) fn write_console(
        &mut self,
        text: String,
        stderr: bool,
        module: usize,
        span: Span,
    ) -> Result<(), RuntimeError> {
        if self.publication_phase == PublicationPhase::HotInitialization {
            let pending = self
                .candidate_console
                .as_ref()
                .and_then(Weak::upgrade)
                .ok_or_else(|| {
                    RuntimeError::new(module, span, "missing hot console transaction")
                })?;
            let result = pending.borrow_mut().push(text, stderr, module, span);
            return result;
        }
        if stderr {
            self.host.eprint(&text);
        } else {
            self.host.print(&text);
        }
        Ok(())
    }
}
