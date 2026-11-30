//! Hydrav Debug Adapter - DAP over stdio.
use std::collections::BTreeSet;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};

use hydrav::debug::{Cmd, Shared};
use serde_json::{json, Value as J};

static SEQ: AtomicU64 = AtomicU64::new(1);

struct DapOut(mpsc::Sender<J>);
impl Write for DapOut {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let s = String::from_utf8_lossy(b).to_string();
        let _ = self.0.send(json!({
            "type": "event", "event": "output",
            "body": { "category": "stdout", "output": s }
        }));
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

fn main() {
    let (tx, rx) = mpsc::channel::<J>();
    let writer = std::thread::spawn(move || {
        let stdout = io::stdout();
        for mut msg in rx {
            msg["seq"] = json!(SEQ.fetch_add(1, Ordering::SeqCst));
            let body = msg.to_string();
            let mut out = stdout.lock();
            let _ = write!(out, "Content-Length: {}\r\n\r\n{}", body.len(), body);
            let _ = out.flush();
        }
    });

    let shared = Shared::new();
    let mut program: Option<String> = None;
    let stdin = io::stdin();
    let mut reader = stdin.lock();

    loop {
        let msg = match read_message(&mut reader) { Some(m) => m, None => break };
        let seq = msg["seq"].as_u64().unwrap_or(0);
        let cmd = msg["command"].as_str().unwrap_or("");
        let args = msg["arguments"].clone();
        let mut ok = true;
        let mut body = json!({});

        match cmd {
            "initialize" => {
                body = json!({
                    "supportsConfigurationDoneRequest": true,
                    "supportsTerminateRequest": true,
                    "supportTerminateDebuggee": true
                });
                let _ = tx.send(json!({"type":"event","event":"initialized"}));
            }
            "launch" => {
                program = args["program"].as_str().map(|s| s.to_string());
                let path = match &program {
                    Some(p) => p.clone(),
                    None => { ok = false; body = json!({"error":{"id":1,"format":"launch needs a program path"}}); String::new() }
                };
                if ok {
                    let src = match std::fs::read_to_string(&path) {
                        Ok(s) => s,
                        Err(e) => { ok = false; body = json!({"error":{"id":2,"format":format!("{}",e)}}); String::new() }
                    };
                    if ok { spawn_program(src, path, shared.clone(), tx.clone()); }
                }
            }
            "setBreakpoints" => {
                let mut set = BTreeSet::new();
                let mut verified = Vec::new();
                if let Some(arr) = args["breakpoints"].as_array() {
                    for b in arr {
                        if let Some(l) = b["line"].as_u64() {
                            set.insert(l as usize);
                            verified.push(json!({"verified": true, "line": l}));
                        }
                    }
                }
                *shared.breakpoints.lock().unwrap() = set;
                body = json!({ "breakpoints": verified });
            }
            "configurationDone" => { shared.started.store(true, Ordering::SeqCst); }
            "threads" => { body = json!({"threads":[{"id":1,"name":"main"}]}); }
            "stackTrace" => {
                let snap = shared.snapshot.lock().unwrap().clone();
                let path = program.clone().unwrap_or_default();
                let mut frames = Vec::new();
                frames.push(json!({
                    "id": 1, "name": snap.stack.last().cloned().unwrap_or_else(|| "main".into()),
                    "line": snap.line, "column": 1,
                    "source": { "path": path, "name": path }
                }));
                for (i, name) in snap.stack.iter().rev().enumerate().skip(1) {
                    frames.push(json!({"id": i+1, "name": name, "line": snap.line, "column": 1}));
                }
                body = json!({"stackFrames": frames, "totalFrames": frames.len()});
            }
            "scopes" => {
                body = json!({"scopes":[{"name":"Variables","variablesReference":1,"expensive":false}]});
            }
            "variables" => {
                let snap = shared.snapshot.lock().unwrap().clone();
                let vars: Vec<J> = snap.vars.iter().map(|(k, v)| json!({
                    "name": k, "value": v, "variablesReference": 0
                })).collect();
                body = json!({"variables": vars});
            }
            "continue" => {
                shared.resume(Cmd::Run, 0);
                body = json!({"allThreadsContinued": true});
            }
            "next" => { let d = shared.snapshot.lock().unwrap().stack.len(); shared.resume(Cmd::StepOver, d); }
            "stepIn" => { let d = shared.snapshot.lock().unwrap().stack.len(); shared.resume(Cmd::StepIn, d + 1); }
            "stepOut" => { let d = shared.snapshot.lock().unwrap().stack.len(); shared.resume(Cmd::StepOut, d); }
            "evaluate" => {
                let name = args["expression"].as_str().unwrap_or("");
                let snap = shared.snapshot.lock().unwrap().clone();
                match snap.vars.iter().find(|(k, _)| k == name) {
                    Some((_, v)) => body = json!({"result": v, "variablesReference": 0}),
                    None => { ok = false; body = json!({"error":{"id":3,"format":format!("no variable `{}`", name)}}); }
                }
            }
            "disconnect" | "terminate" => {
                let _ = tx.send(json!({"type":"response","request_seq":seq,"success":true,"command":cmd}));
                let _ = tx.send(json!({"type":"event","event":"terminated"}));
                std::thread::sleep(std::time::Duration::from_millis(60));
                std::process::exit(0);
            }
            _ => {}
        }

        let _ = tx.send(json!({
            "type":"response","request_seq":seq,"success":ok,"command":cmd,"body":body
        }));
    }
    drop(tx);
    let _ = writer.join();
}

fn spawn_program(src: String, path: String, shared: Arc<Shared>, tx: mpsc::Sender<J>) {
    std::thread::spawn(move || {
        use hydrav::debug::Hook;
        use hydrav::interp::Interp;
        use std::rc::Rc;

        let _ = &path;
        let mut it = Interp::with_io(
            Box::new(DapOut(tx.clone())),
            Box::new(std::io::Cursor::new(String::new())),
        );
        it.debug = Some(Rc::new(Hook::new(shared.clone(), &src)));

        let result = (|| -> Result<(), String> {
            let prog = hydrav::parser::parse(&src).map_err(|e| e.message)?;
            hydrav::check::check(&prog).map_err(|e| e.message)?;
            it.run(&prog).map_err(|e| e.message)
        })();

        if let Err(e) = result {
            let _ = tx.send(json!({
                "type":"event","event":"output",
                "body":{"category":"stderr","output":format!("hydrav error: {}\n", e)}
            }));
        }
        let _ = tx.send(json!({"type":"event","event":"terminated"}));
    });
}

fn read_message<R: BufRead>(r: &mut R) -> Option<J> {
    let mut len = 0usize;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 { return None; }
        let t = line.trim();
        if t.is_empty() { break; }
        if let Some(v) = t.strip_prefix("Content-Length:") {
            len = v.trim().parse().ok()?;
        }
    }
    if len == 0 { return None; }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}