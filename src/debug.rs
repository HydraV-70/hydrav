//! Debug hooks: breakpoints, stepping, and variable snapshots.
//!
//! The interpreter runs on one thread; the DAP server on another. They share
//! only `Arc<Mutex<..>>` state containing *serialised* snapshots, never `Rc`.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::diagnostics::Span;
use crate::value::EnvRef;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd { Run, StepIn, StepOver, StepOut }

#[derive(Clone, Default, Debug)]
pub struct Snapshot {
    pub line: usize,
    pub stack: Vec<String>,
    pub vars: Vec<(String, String)>,
}

pub struct Shared {
    pub breakpoints: Mutex<BTreeSet<usize>>,
    pub cmd: Mutex<Cmd>,
    pub snapshot: Mutex<Snapshot>,
    pub paused: AtomicBool,
    pub started: AtomicBool,
    pub depth_at_step: AtomicUsize,
}

impl Shared {
    pub fn new() -> Arc<Shared> {
        Arc::new(Shared {
            breakpoints: Mutex::new(BTreeSet::new()),
            cmd: Mutex::new(Cmd::Run),
            snapshot: Mutex::new(Snapshot::default()),
            paused: AtomicBool::new(false),
            started: AtomicBool::new(false),
            depth_at_step: AtomicUsize::new(0),
        })
    }
    pub fn resume(&self, cmd: Cmd, depth: usize) {
        *self.cmd.lock().unwrap() = cmd;
        self.depth_at_step.store(depth, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
    }
}

pub struct Hook {
    pub shared: Arc<Shared>,
    line_starts: Vec<usize>,
}

impl Hook {
    pub fn new(shared: Arc<Shared>, src: &str) -> Hook {
        let mut starts = vec![0usize];
        for (i, c) in src.char_indices() {
            if c == '\n' { starts.push(i + 1); }
        }
        Hook { shared, line_starts: starts }
    }

    fn line_of(&self, span: Span) -> usize {
        match self.line_starts.binary_search(&span.start) {
            Ok(i) => i + 1,
            Err(i) => i.max(1),
        }
    }

    /// Called by the interpreter before every statement.
    pub fn on_stmt(&self, span: Span, stack: &[String], env: &EnvRef) {
        while !self.shared.started.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        let line = self.line_of(span);
        let depth = stack.len();
        let cmd = *self.shared.cmd.lock().unwrap();
        let step_depth = self.shared.depth_at_step.load(Ordering::SeqCst);

        let stop = match cmd {
            Cmd::Run => self.shared.breakpoints.lock().unwrap().contains(&line),
            Cmd::StepIn => true,
            Cmd::StepOver => depth <= step_depth,
            Cmd::StepOut => depth < step_depth,
        };
        if !stop { return; }

        let vars: Vec<(String, String)> = env.borrow().vars.iter()
            .map(|(k, v)| (k.clone(), v.repr()))
            .collect();
        *self.shared.snapshot.lock().unwrap() = Snapshot {
            line,
            stack: stack.to_vec(),
            vars,
        };
        self.shared.paused.store(true, Ordering::SeqCst);
        while self.shared.paused.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}