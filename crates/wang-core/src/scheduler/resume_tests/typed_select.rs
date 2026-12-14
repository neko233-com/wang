//! Drive the only spare worker through an actual parent callback. Do not
//! replace any Wang channel action, terminal outcome, registration or Join.
use super::*;
use crate::builtins::probe_task_registry;
use crate::ir::MAX_RESUMABLE_TASKS;

type Observed = ([i64; 3], i64, Option<i64>);

struct Observer {
    pool: Arc<Scheduler>,
    mode: &'static str,
    pending: Option<mpsc::Receiver<Observed>>,
    current: Option<Observed>,
    delivered: usize,
    selected: usize,
    done: bool,
}

impl crate::Host for Observer {
    fn print(&mut self, text: &str) {
        match text {
            "dispatch\n" => {
                if self.mode == "parent refusal" {
                    assert_eq!(self.pool.workers.swap(0, Ordering::SeqCst), 4);
                    return;
                }
                if self.delivered >= 2 {
                    return;
                }
                let (tx, rx) = mpsc::channel();
                self.pending = Some(rx);
                let pool = self.pool.clone();
                let wrong = self.mode == "wrong entry";
                self.pool.enqueue(Work::Probe(Box::new(move || {
                    // Three gated targets still occupy the other workers.
                    let mut work = pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
                    let Work::Ordinary(job) = &mut work else {
                        panic!("missing ordinary parent")
                    };
                    let Some(crate::interp::JobPermit::Select(entry)) = &job.scope else {
                        panic!("missing grant")
                    };
                    let observe = entry.inspect_after_send();
                    if wrong {
                        job.name = "gated".into();
                    }
                    assert!(pool.enqueue(work));
                    pool.enqueue(Work::Probe(Box::new(move || {
                        let _ = tx.send(observe());
                    })));
                })));
            }
            "observer\n" => {
                self.delivered += 1;
                if self.delivered > 2 {
                    return;
                }
                let observed = self.pending.take().unwrap().recv_timeout(TIMEOUT).unwrap();
                let (targets, scope, child) = observed;
                let child = child.expect("observed seed, not published child");
                assert!(!targets.contains(&child));
                let failed = self.mode == "capacity";
                assert_eq!(probe_resume(child), (0, false, failed));
                assert_eq!(probe_resume(scope), (0, false, failed));
                assert_eq!(probe_scope(scope), (usize::from(!failed), true, failed));
                assert_eq!(probe_resume(targets[0]).0, usize::from(!failed));
                assert_eq!(probe_resume(targets[1]).0 + probe_resume(targets[2]).0, 0);
                self.current = Some(observed);
            }
            "selected\n" => {
                self.selected += 1;
                if self.selected > 2 {
                    return;
                }
                let (targets, _, _) = self.current.unwrap();
                let active = self.selected;
                let stop = Instant::now() + TIMEOUT;
                // PC1 publishes 1 just before the frame registers again.
                while probe_resume(targets[active]).0 == 0 {
                    assert!(
                        Instant::now() < stop,
                        "selected target did not get its waiter"
                    );
                    std::thread::yield_now();
                }
                assert_eq!(probe_resume(targets[0]), (0, active == 2, false));
                assert_eq!(probe_resume(targets[active]), (1, false, false));
                assert_eq!(probe_resume(targets[3 - active]), (0, false, false));
                if self.mode == "trigger refusal" {
                    assert_eq!(self.pool.workers.swap(0, Ordering::SeqCst), 4);
                }
            }
            "100 conditional scope races\n" => self.done = true,
            other => panic!("{other:?}"),
        }
    }
    fn eprint(&mut self, text: &str) {
        panic!("{text}")
    }
    fn now_ms(&mut self) -> i64 {
        0
    }
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_scoped_select_preserves_the_seed_ack_and_one_live_waiter() {
    let source = include_str!("../../../tests/support/typed_unit_branch_scope_race.wang.txt")
        .replacen("let scope =", "Io.Println(\"dispatch\"); let scope =", 1)
        .replacen(
            "let waiting = children.Receive();",
            "let waiting = children.Receive(); Io.Println(\"observer\");",
            1,
        )
        .replacen(
            "let trigger =",
            "Io.Println(\"selected\"); let trigger =",
            1,
        );
    let p = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
    for (mode, workers, delivered, selected, terminal, error) in [
        ("too few", 3, 0, 0, 0, "four live workers"),
        (
            "parent refusal",
            4,
            0,
            0,
            4,
            "could not dispatch checked select work",
        ),
        ("wrong entry", 4, 0, 0, 4, "channel is closed for receive"),
        ("capacity", 4, 1, 0, 5, "channel is closed for receive"),
        (
            "trigger refusal",
            4,
            1,
            1,
            6,
            "could not dispatch checked select work",
        ),
        ("success", 4, 100, 100, 600, ""),
    ] {
        let pool = Scheduler::new(workers, Arc::default());
        let occupied = if mode == "capacity" {
            MAX_RESUMABLE_TASKS
        } else {
            0
        };
        pool.resumable.store(occupied, Ordering::SeqCst);
        let mut vm = Vm::new(Observer {
            pool: pool.clone(),
            mode,
            pending: None,
            current: None,
            delivered: 0,
            selected: 0,
            done: false,
        });
        vm.attach_scheduler(pool.clone());
        vm.load(p.clone(), false).unwrap();
        for name in ["parent", "branch"] {
            assert!(vm.run_function(p.entry, name, vec![]).is_err());
        }
        let result = vm.run();
        if mode.ends_with("refusal") {
            assert_eq!(pool.workers.swap(workers, Ordering::SeqCst), 0);
        }
        if error.is_empty() {
            assert_eq!(result.unwrap(), 0);
        } else {
            let diagnostics = result.unwrap_err();
            assert!(
                diagnostics.iter().any(|d| d.message.contains(error)),
                "{mode}: {diagnostics:?}"
            );
        }
        assert_eq!(vm.host().done, error.is_empty(), "{mode}");
        assert_eq!(vm.host().delivered, delivered, "{mode}");
        assert_eq!(vm.host().selected, selected, "{mode}");
        assert_eq!(pool.resumable.swap(0, Ordering::SeqCst), occupied, "{mode}");
        assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0, "{mode}");
        assert_eq!(pool.workers.load(Ordering::SeqCst), workers, "{mode}");
        assert_eq!(
            probe_task_registry(pool.identity()),
            (0, terminal, 0, 0),
            "{mode}"
        );
    }
}
