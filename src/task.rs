//! Message-passing concurrency: channels and isolated workers.
//!
//! Workers get their own interpreter and a copy of every function definition.
//! Values cross channels as JSON snapshots, so no mutable state is shared.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use crate::ast::Stmt;
use crate::diagnostics::Span;
use crate::stdlib::{json_to_value, value_to_json};
use crate::value::Value;

#[derive(Default)]
struct Chan { queue: VecDeque<String>, closed: bool }

static CHANNELS: Mutex<BTreeMap<u64, Chan>> = Mutex::new(BTreeMap::new());
static NEXT_CHAN: AtomicU64 = AtomicU64::new(1);
static FUNCS: Mutex<BTreeMap<String, (Vec<String>, Vec<Stmt>)>> = Mutex::new(BTreeMap::new());
static NEXT_WORKER: AtomicU64 = AtomicU64::new(1);
static WORKERS: Mutex<BTreeMap<u64, std::thread::JoinHandle<bool>>> = Mutex::new(BTreeMap::new());

fn sp() -> Span { Span::new(0, 0) }

/// Called by the interpreter whenever a `make` runs.
pub fn register_function(name: &str, params: &[String], body: &[Stmt]) {
    FUNCS.lock().unwrap().insert(name.to_string(), (params.to_vec(), body.to_vec()));
}

pub fn channel() -> u64 {
    let id = NEXT_CHAN.fetch_add(1, Ordering::Relaxed);
    CHANNELS.lock().unwrap().insert(id, Chan::default());
    id
}

pub fn send(id: u64, v: &Value) -> Result<(), String> {
    let s = value_to_json(v, sp()).map_err(|e| e.message)?;
    let mut m = CHANNELS.lock().unwrap();
    let c = m.get_mut(&id).ok_or_else(|| format!("there is no channel numb({})", id))?;
    if c.closed { return Err("this channel is closed".into()); }
    c.queue.push_back(s);
    Ok(())
}

pub fn try_recv(id: u64) -> Result<Value, String> {
    let mut m = CHANNELS.lock().unwrap();
    let c = m.get_mut(&id).ok_or_else(|| format!("there is no channel numb({})", id))?;
    match c.queue.pop_front() {
        Some(s) => json_to_value(&s, sp()).map_err(|e| e.message),
        None => Ok(Value::Nothing),
    }
}

pub fn recv(id: u64) -> Result<Value, String> {
    loop {
        let got = {
            let mut m = CHANNELS.lock().unwrap();
            let c = m.get_mut(&id).ok_or_else(|| format!("there is no channel numb({})", id))?;
            match c.queue.pop_front() {
                Some(s) => Some(s),
                None => {
                    if c.closed { return Ok(Value::Nothing); }
                    None
                }
            }
        };
        if let Some(s) = got {
            return json_to_value(&s, sp()).map_err(|e| e.message);
        }
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::sleep(std::time::Duration::from_millis(2));
        #[cfg(target_arch = "wasm32")]
        return Ok(Value::Nothing);
    }
}

pub fn close(id: u64) {
    if let Some(c) = CHANNELS.lock().unwrap().get_mut(&id) { c.closed = true; }
}
pub fn is_closed(id: u64) -> bool {
    CHANNELS.lock().unwrap().get(&id).map(|c| c.closed).unwrap_or(true)
}
pub fn len(id: u64) -> usize {
    CHANNELS.lock().unwrap().get(&id).map(|c| c.queue.len()).unwrap_or(0)
}

pub fn spawn(name: &str, args: &[Value]) -> Result<u64, String> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (name, args);
        Err("workers are not available in the browser build".into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (params, _body) = FUNCS.lock().unwrap().get(name).cloned()
            .ok_or_else(|| format!("I do not know a function named `{}`", name))?;
        if params.len() != args.len() {
            return Err(format!("{} needs {} value{}, but you gave {}",
                name, params.len(), if params.len() == 1 { "" } else { "s" }, args.len()));
        }
        let all: Vec<(String, Vec<String>, Vec<Stmt>)> = FUNCS.lock().unwrap()
            .iter().map(|(k, (p, b))| (k.clone(), p.clone(), b.clone())).collect();

        let mut arg_s = Vec::new();
        for a in args { arg_s.push(value_to_json(a, sp()).map_err(|e| e.message)?); }
        let fname = name.to_string();

        let handle = std::thread::spawn(move || {
            use crate::interp::Interp;
            use crate::value::Func;
            use std::rc::Rc;

            let mut it = Interp::with_io(
                Box::new(std::io::stdout()),
                Box::new(std::io::Cursor::new(String::new())),
            );
            let g = it.globals.clone();
            for (n, p, b) in &all {
                let f = Value::Func(Rc::new(Func {
                    name: n.clone(), params: p.clone(), body: b.clone(), env: g.clone(),
                }));
                g.borrow_mut().define(n, f);
            }
            let mut vals = Vec::new();
            for s in &arg_s {
                match json_to_value(s, sp()) { Ok(v) => vals.push(v), Err(_) => return false }
            }
            it.call_named(&fname, vals).is_ok()
        });

        let id = NEXT_WORKER.fetch_add(1, Ordering::Relaxed);
        WORKERS.lock().unwrap().insert(id, handle);
        Ok(id)
    }
}

pub fn join(id: u64) -> Result<bool, String> {
    let h = WORKERS.lock().unwrap().remove(&id);
    match h {
        Some(h) => Ok(h.join().unwrap_or(false)),
        None => Err(format!("there is no worker numb({})", id)),
    }
}