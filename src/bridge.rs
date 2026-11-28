//! Out-of-process bridges to Python and Node.js. Zero Rust dependencies.
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use crate::diagnostics::{Error, Span};
use crate::stdlib;
use crate::value::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Runtime { Python, Js }

impl Runtime {
    pub fn label(&self) -> &'static str {
        match self { Runtime::Python => "python", Runtime::Js => "js" }
    }
    fn worker_file(&self) -> &'static str {
        match self { Runtime::Python => "py_worker.py", Runtime::Js => "js_worker.js" }
    }
    fn programs(&self) -> &'static [&'static str] {
        match self { Runtime::Python => &["python", "python3", "py"], Runtime::Js => &["node"] }
    }
    pub fn from_name(n: &str) -> Option<Runtime> {
        match n { "python" => Some(Runtime::Python), "js" | "node" => Some(Runtime::Js), _ => None }
    }
}

pub fn default_dir() -> PathBuf {
    if let Ok(p) = std::env::var("HYDRAV_WORKERS") { return PathBuf::from(p); }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            let cand = d.join("workers");
            if cand.exists() { return cand; }
        }
    }
    PathBuf::from("workers")
}

struct Worker {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<String>,
    id: u64,
    broken: bool,
}

impl Worker {
    fn spawn(rt: Runtime, dir: &Path, allow: &[String], span: Span) -> Result<Worker, Error> {
        let script = dir.join(rt.worker_file());
        if !script.exists() {
            return Err(Error::new(
                format!("I cannot find the {} worker at {}", rt.label(), script.display()), span)
                .with_hint("put the workers/ folder next to hydrav, or set HYDRAV_WORKERS"));
        }
        let mut last = String::from("not found on PATH");
        for prog in rt.programs() {
            let mut cmd = Command::new(prog);
            cmd.arg(&script).arg(allow.join(","))
                .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit());
            match cmd.spawn() {
                Ok(mut child) => {
                    let stdin = child.stdin.take().unwrap();
                    let stdout = child.stdout.take().unwrap();
                    let (tx, rx) = mpsc::channel();
                    std::thread::spawn(move || {
                        for line in BufReader::new(stdout).lines() {
                            match line {
                                Ok(l) => { if tx.send(l).is_err() { break; } }
                                Err(_) => break,
                            }
                        }
                    });
                    return Ok(Worker { child, stdin, rx, id: 0, broken: false });
                }
                Err(e) => last = format!("{}", e),
            }
        }
        let hint = match rt {
            Runtime::Python => "install Python 3 and make sure `python` is on PATH",
            Runtime::Js => "install Node.js and make sure `node` is on PATH",
        };
        Err(Error::new(format!("I could not start {}: {}", rt.label(), last), span).with_hint(hint))
    }

    fn call(&mut self, module: &str, path: &str, args: &[Value],
            timeout: Duration, span: Span) -> Result<Value, Error> {
        self.id += 1;
        let mut req = format!("{{\"id\":{},\"mod\":", self.id);
        req.push_str(&stdlib::value_to_json(&Value::text(module), span)?);
        req.push_str(",\"fn\":");
        req.push_str(&stdlib::value_to_json(&Value::text(path), span)?);
        req.push_str(",\"args\":[");
        for (i, a) in args.iter().enumerate() {
            if i > 0 { req.push(','); }
            req.push_str(&stdlib::value_to_json(a, span)?);
        }
        req.push_str("]}\n");

        if self.stdin.write_all(req.as_bytes()).and_then(|_| self.stdin.flush()).is_err() {
            self.broken = true;
            return Err(Error::new("the library worker stopped talking", span)
                .with_hint("it will be restarted on the next call"));
        }

        match self.rx.recv_timeout(timeout) {
            Ok(line) => {
                let resp = stdlib::json_to_value(&line, span)?;
                if let Value::Map(m) = resp {
                    let m = m.borrow();
                    if matches!(m.get("ok"), Some(Value::Bool(true))) {
                        return Ok(m.get("value").cloned().unwrap_or(Value::Nothing));
                    }
                    let msg = match m.get("error") {
                        Some(Value::Text(t)) => t.to_string(),
                        _ => "unknown worker error".into(),
                    };
                    return Err(Error::new(format!("{}.{}: {}", module, path, msg), span)
                        .with_hint("this error came from the library, not from Hydrav"));
                }
                self.broken = true;
                Err(Error::new("the worker sent a reply I cannot read", span))
            }
            Err(RecvTimeoutError::Timeout) => {
                self.broken = true;
                let _ = self.child.kill();
                let _ = self.child.wait();
                Err(Error::new(format!("{}.{} took longer than {} ms", module, path, timeout.as_millis()), span)
                    .with_hint("raise limits.call_timeout_ms in hydrav.json, or send fewer, bigger calls"))
            }
            Err(RecvTimeoutError::Disconnected) => {
                self.broken = true;
                Err(Error::new("the library worker exited unexpectedly", span)
                    .with_hint("is the package installed?  pip install <package>  /  npm i <package>"))
            }
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); }
}

pub struct Pool {
    dir: PathBuf,
    workers: BTreeMap<Runtime, Worker>,
    pub allow: BTreeMap<Runtime, Vec<String>>,
    pub timeout: Duration,
}

impl Pool {
    pub fn new(dir: PathBuf) -> Pool {
        Pool { dir, workers: BTreeMap::new(), allow: BTreeMap::new(), timeout: Duration::from_millis(5000) }
    }
    pub fn permit(&mut self, rt: Runtime, pkg: &str) {
        let e = self.allow.entry(rt).or_default();
        if !e.iter().any(|p| p == pkg) { e.push(pkg.to_string()); }
    }
    fn permitted(&self, rt: Runtime, pkg: &str) -> bool {
        self.allow.get(&rt).map(|v| v.iter().any(|p| p == pkg)).unwrap_or(false)
    }
    pub fn call(&mut self, rt: Runtime, pkg: &str, path: &str,
                args: &[Value], span: Span) -> Result<Value, Error> {
        if !self.permitted(rt, pkg) {
            return Err(Error::new(
                format!("this script is not allowed to use {} package `{}`", rt.label(), pkg), span)
                .with_hint(format!("add \"{}\" to allow.{} in hydrav.json, or run with --allow {}:{}",
                    pkg, rt.label(), rt.label(), pkg)));
        }
        if !self.workers.contains_key(&rt) {
            let allow = self.allow.get(&rt).cloned().unwrap_or_default();
            let w = Worker::spawn(rt, &self.dir, &allow, span)?;
            self.workers.insert(rt, w);
        }
        let timeout = self.timeout;
        let w = self.workers.get_mut(&rt).unwrap();
        let r = w.call(pkg, path, args, timeout, span);
        if w.broken { self.workers.remove(&rt); }
        r
    }
}