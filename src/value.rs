//! Runtime values, environments, native-function interface.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::rc::Rc;

use crate::ast::Stmt;
use crate::diagnostics::{Error, Span};

pub type EnvRef = Rc<RefCell<Env>>;

pub struct Env { pub vars: BTreeMap<String, Value>, pub parent: Option<EnvRef> }

impl Env {
    pub fn new(parent: Option<EnvRef>) -> EnvRef {
        Rc::new(RefCell::new(Env { vars: BTreeMap::new(), parent }))
    }
    pub fn get(&self, name: &str) -> Option<Value> {
        if let Some(v) = self.vars.get(name) { return Some(v.clone()); }
        match &self.parent { Some(p) => p.borrow().get(name), None => None }
    }
    pub fn define(&mut self, name: &str, v: Value) { self.vars.insert(name.to_string(), v); }
    pub fn assign(&mut self, name: &str, v: Value) {
        if self.vars.contains_key(name) { self.vars.insert(name.to_string(), v); return; }
        if let Some(p) = &self.parent {
            if p.borrow().get(name).is_some() { p.borrow_mut().assign(name, v); return; }
        }
        self.vars.insert(name.to_string(), v);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arity { Exactly(usize), AtLeast(usize), Range(usize, usize) }

impl Arity {
    pub fn check(&self, got: usize, name: &str, span: Span) -> Result<(), Error> {
        let ok = match self {
            Arity::Exactly(n) => got == *n,
            Arity::AtLeast(n) => got >= *n,
            Arity::Range(a, b) => got >= *a && got <= *b,
        };
        if ok { return Ok(()); }
        let want = match self {
            Arity::Exactly(n) => format!("{} value{}", n, if *n == 1 { "" } else { "s" }),
            Arity::AtLeast(n) => format!("at least {} values", n),
            Arity::Range(a, b) => format!("{} to {} values", a, b),
        };
        Err(Error::new(format!("{} needs {}, but you gave {}", name, want, got), span)
            .with_hint("check the values inside the ( ) of the call"))
    }
}

pub type NativeFn = Rc<dyn Fn(&[Value], Span) -> Result<Value, Error>>;
pub struct Native { pub name: String, pub arity: Arity, pub f: NativeFn }
pub struct Module { pub name: String, pub items: BTreeMap<String, Value> }
pub struct Func { pub name: String, pub params: Vec<String>, pub body: Vec<Stmt>, pub env: EnvRef }
/// A handle to an out-of-process library (Python / Node).
pub struct BridgeRef { pub runtime: String, pub package: String }

#[derive(Clone)]
pub enum Value {
    Num(f64),
    Text(Rc<str>),
    Bool(bool),
    List(Rc<RefCell<Vec<Value>>>),
    Map(Rc<RefCell<BTreeMap<String, Value>>>),
    Func(Rc<Func>),
    Native(Rc<Native>),
    Module(Rc<Module>),
    Bridge(Rc<BridgeRef>),
    Nothing,
}

pub fn fmt_num(n: f64) -> String {
    if n.is_nan() { return "nan".into(); }
    if n.is_infinite() { return if n > 0.0 { "inf".into() } else { "-inf".into() }; }
    if n == n.trunc() && n.abs() < 1e15 { format!("{}", n as i64) } else { format!("{}", n) }
}

impl Value {
    pub fn text(s: impl AsRef<str>) -> Value { Value::Text(Rc::from(s.as_ref())) }
    pub fn list(v: Vec<Value>) -> Value { Value::List(Rc::new(RefCell::new(v))) }
    pub fn map(m: BTreeMap<String, Value>) -> Value { Value::Map(Rc::new(RefCell::new(m))) }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Num(_) => "numb", Value::Text(_) => "text", Value::Bool(_) => "bool",
            Value::List(_) => "list", Value::Map(_) => "map", Value::Func(_) => "function",
            Value::Native(_) => "library function", Value::Module(_) => "library",
            Value::Bridge(_) => "library", Value::Nothing => "nul",
        }
    }
    pub fn display(&self) -> String {
        match self { Value::Text(s) => s.to_string(), other => other.repr() }
    }
    pub fn repr(&self) -> String { self.repr_at(0) }

    fn repr_at(&self, d: usize) -> String {
        if d > 16 { return "...".into(); }
        match self {
            Value::Num(n) => fmt_num(*n),
            Value::Text(s) => format!("\"{}\"", s),
            Value::Bool(b) => if *b { "tru(y)".into() } else { "fal(n)".into() },
            Value::Nothing => "nul()".into(),
            Value::List(l) => format!("[{}]",
                l.borrow().iter().map(|v| v.repr_at(d + 1)).collect::<Vec<_>>().join(", ")),
            Value::Map(m) => {
                let mut o = String::from("{");
                let mut first = true;
                for (k, v) in m.borrow().iter() {
                    if !first { o.push_str(", "); }
                    first = false;
                    let _ = write!(o, "{}: {}", k, v.repr_at(d + 1));
                }
                o.push('}');
                o
            }
            Value::Func(f) => format!("function {}()", f.name),
            Value::Native(n) => format!("library function {}", n.name),
            Value::Module(m) => format!("library {}", m.name),
            Value::Bridge(b) => format!("{} library {}", b.runtime, b.package),
        }
    }

    pub fn as_num(&self, ctx: &str, span: Span) -> Result<f64, Error> {
        match self {
            Value::Num(n) => Ok(*n),
            other => Err(Error::new(format!("{} needs a numb, but got {}", ctx, other.type_name()), span)
                .with_hint("convert text to a numb with call convert.numb(text(12))")),
        }
    }
    pub fn as_text(&self, ctx: &str, span: Span) -> Result<String, Error> {
        match self {
            Value::Text(s) => Ok(s.to_string()),
            other => Err(Error::new(format!("{} needs text, but got {}", ctx, other.type_name()), span)
                .with_hint("convert a numb to text with call convert.text(let(x))")),
        }
    }
    pub fn as_bool(&self, ctx: &str, span: Span) -> Result<bool, Error> {
        match self {
            Value::Bool(b) => Ok(*b),
            other => Err(Error::new(format!("{} needs tru(y) or fal(n), but got {}", ctx, other.type_name()), span)
                .with_hint("compare values first, for example: let(x) is bigger than numb(0)")),
        }
    }
}

pub fn equals(a: &Value, b: &Value) -> bool { deep_eq(a, b, 0) }

fn deep_eq(a: &Value, b: &Value, d: usize) -> bool {
    if d > 64 { return false; }
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => x == y,
        (Value::Text(x), Value::Text(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Nothing, Value::Nothing) => true,
        (Value::List(x), Value::List(y)) => {
            if Rc::ptr_eq(x, y) { return true; }
            let x = x.borrow(); let y = y.borrow();
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(a, b)| deep_eq(a, b, d + 1))
        }
        (Value::Map(x), Value::Map(y)) => {
            if Rc::ptr_eq(x, y) { return true; }
            let x = x.borrow(); let y = y.borrow();
            x.len() == y.len() && x.iter().all(|(k, v)| match y.get(k) {
                Some(o) => deep_eq(v, o, d + 1), None => false,
            })
        }
        (Value::Func(x), Value::Func(y)) => Rc::ptr_eq(x, y),
        (Value::Native(x), Value::Native(y)) => Rc::ptr_eq(x, y),
        (Value::Module(x), Value::Module(y)) => Rc::ptr_eq(x, y),
        (Value::Bridge(x), Value::Bridge(y)) => x.runtime == y.runtime && x.package == y.package,
        _ => false,
    }
}