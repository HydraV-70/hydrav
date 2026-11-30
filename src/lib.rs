//! Hydrav - simple English programming with Rust, Python and JS ecosystems.
pub mod add;
pub mod ast;
pub mod bridge;
pub mod check;
pub mod desugar;
pub mod diagnostics;
pub mod formatter;
pub mod highlight;
pub mod interp;
pub mod lexer;
pub mod native;
pub mod parser;
pub mod repl;
pub mod stdlib;
pub mod value;
pub mod codegen;
pub mod compile;
pub mod rt;
pub mod task;
pub mod debug;




use std::cell::RefCell;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use diagnostics::Error;
use interp::Interp;
use value::Value;

pub fn check_source(src: &str) -> Result<(), Error> {
    let prog = parser::parse(src)?;
    check::check(&prog)
}

/// Read `hydrav.json` and grant the permissions it lists.
pub fn load_manifest(pool: &mut bridge::Pool, dir: &Path) {
    let p = dir.join("hydrav.json");
    let text = match std::fs::read_to_string(&p) { Ok(t) => t, Err(_) => return };
    let span = diagnostics::Span::new(0, 0);
    if let Ok(Value::Map(root)) = stdlib::json_to_value(&text, span) {
        let root = root.borrow();
        if let Some(Value::Map(a)) = root.get("allow") {
            for (k, v) in a.borrow().iter() {
                if let (Some(rt), Value::List(list)) = (bridge::Runtime::from_name(k), v) {
                    for item in list.borrow().iter() {
                        if let Value::Text(t) = item { pool.permit(rt, t); }
                    }
                }
            }
        }
        if let Some(Value::Map(l)) = root.get("limits") {
            if let Some(Value::Num(ms)) = l.borrow().get("call_timeout_ms") {
                pool.timeout = Duration::from_millis(*ms as u64);
            }
        }
    }
}

fn prepare(it: &mut Interp, script_dir: &Path) {
    it.base_dir = script_dir.to_path_buf();
    load_manifest(&mut it.bridges, script_dir);
    if let Ok(cwd) = std::env::current_dir() { load_manifest(&mut it.bridges, &cwd); }
}

pub fn run_source(src: &str, args: Vec<String>) -> Result<(), Error> {
    let prog = parser::parse(src)?;
    check::check(&prog)?;
    let mut it = Interp::new();
    it.script_args = args;
    prepare(&mut it, Path::new("."));
    it.run(&prog)
}

pub fn run_file(path: &Path, args: Vec<String>) -> Result<(), Error> {
    let src = std::fs::read_to_string(path).map_err(|e| {
        Error::new(format!("I could not open `{}`: {}", path.display(), e), diagnostics::Span::new(0, 0))
    })?;
    let prog = parser::parse(&src)?;
    check::check(&prog)?;
    let mut it = Interp::new();
    it.script_args = args;
    let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    prepare(&mut it, &dir);
    it.run(&prog)
}

pub struct SharedBuf(pub Rc<RefCell<Vec<u8>>>);
impl Write for SharedBuf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

pub fn run_with_io(src: &str, input: &str, args: Vec<String>) -> (String, Result<(), Error>) {
    let buf = Rc::new(RefCell::new(Vec::new()));
    let res = (|| -> Result<(), Error> {
        let prog = parser::parse(src)?;
        check::check(&prog)?;
        let mut it = Interp::with_io(
            Box::new(SharedBuf(buf.clone())),
            Box::new(Cursor::new(input.to_string())),
        );
        it.script_args = args;
        it.run(&prog)
    })();
    let text = String::from_utf8_lossy(&buf.borrow()).to_string();
    (text, res)
}