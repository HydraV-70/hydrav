//! The Hydrav standard library - pure std Rust, no external crates.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
#[allow(unused_imports)]
use std::time::{SystemTime, UNIX_EPOCH};

use crate::diagnostics::{Error, Span};
use crate::value::{fmt_num, Arity, Module, Native, Value};

const A0: Arity = Arity::Exactly(0);
const A1: Arity = Arity::Exactly(1);
const A2: Arity = Arity::Exactly(2);
const A3: Arity = Arity::Exactly(3);

struct Builder { name: String, items: BTreeMap<String, Value> }

impl Builder {
    fn new(name: &str) -> Builder { Builder { name: name.into(), items: BTreeMap::new() } }
    fn add(&mut self, name: &str, arity: Arity, f: impl Fn(&[Value], Span) -> Result<Value, Error> + 'static) {
        let full = format!("{}.{}", self.name, name);
        self.items.insert(name.into(), Value::Native(Rc::new(Native { name: full, arity, f: Rc::new(f) })));
    }
    fn val(&mut self, name: &str, v: Value) { self.items.insert(name.into(), v); }
    fn build(self) -> Value { Value::Module(Rc::new(Module { name: self.name, items: self.items })) }
}

fn arg<'a>(a: &'a [Value], i: usize, s: Span) -> Result<&'a Value, Error> {
    a.get(i).ok_or_else(|| Error::new("a value is missing in this call", s))
}
fn num(a: &[Value], i: usize, ctx: &str, s: Span) -> Result<f64, Error> { arg(a, i, s)?.as_num(ctx, s) }
fn txt(a: &[Value], i: usize, ctx: &str, s: Span) -> Result<String, Error> { arg(a, i, s)?.as_text(ctx, s) }
fn lst<'a>(a: &'a [Value], i: usize, ctx: &str, s: Span) -> Result<&'a Rc<RefCell<Vec<Value>>>, Error> {
    match arg(a, i, s)? {
        Value::List(l) => Ok(l),
        other => Err(Error::new(format!("{} needs a list, but got {}", ctx, other.type_name()), s)),
    }
}
fn mp<'a>(a: &'a [Value], i: usize, ctx: &str, s: Span) -> Result<&'a Rc<RefCell<BTreeMap<String, Value>>>, Error> {
    match arg(a, i, s)? {
        Value::Map(m) => Ok(m),
        other => Err(Error::new(format!("{} needs a map, but got {}", ctx, other.type_name()), s)),
    }
}
fn idx(n: f64, ctx: &str, s: Span) -> Result<usize, Error> {
    if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
        return Err(Error::new(format!("{} needs a whole numb like numb(0)", ctx), s));
    }
    Ok(n as usize)
}
fn clamp_range(start: f64, end: f64, len: usize) -> (usize, usize) {
    let a = (start.max(0.0) as usize).min(len);
    let b = (end.max(0.0) as usize).min(len);
    (a, b.max(a))
}

thread_local! { static ARGS: RefCell<Vec<String>> = RefCell::new(Vec::new()); }
pub fn set_args(a: Vec<String>) { ARGS.with(|x| *x.borrow_mut() = a); }

static RNG: AtomicU64 = AtomicU64::new(0x2545F4914F6CDD1D);
fn next_u64() -> u64 {
    let mut x = RNG.load(Ordering::Relaxed);
    x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
    RNG.store(x, Ordering::Relaxed);
    x.wrapping_mul(0x2545F4914F6CDD1D)
}
fn next_f64() -> f64 { (next_u64() >> 11) as f64 / ((1u64 << 53) as f64) }

pub fn module_names() -> Vec<String> {
    ["convert", "file", "json", "list", "map", "math", "random", "sys", "task", "text", "time"]
        .iter().map(|s| s.to_string()).collect()
}
fn epoch_nanos() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(12345) }
    #[cfg(target_arch = "wasm32")]
    { 0x9E37_79B9_7F4A_7C15 }
}

pub fn builtin_modules() -> BTreeMap<String, Value> {
    RNG.store(epoch_nanos() | 1, Ordering::Relaxed);
    let mut o: BTreeMap<String, Value> = BTreeMap::new();
    o.insert("math".to_string(), math());
    o.insert("text".to_string(), text());
    o.insert("list".to_string(), list());
    o.insert("map".to_string(), map());
    o.insert("convert".to_string(), convert());
    o.insert("time".to_string(), time());
    o.insert("file".to_string(), file());
    o.insert("random".to_string(), random());
    o.insert("sys".to_string(), sys());
    o.insert("task".to_string(), task());
    o.insert("json".to_string(), json());
    o
}

fn math() -> Value {
    let mut b = Builder::new("math");
    b.add("sqrt", A1, |a, s| Ok(Value::Num(num(a, 0, "math.sqrt", s)?.sqrt())));
    b.add("abs", A1, |a, s| Ok(Value::Num(num(a, 0, "math.abs", s)?.abs())));
    b.add("pow", A2, |a, s| Ok(Value::Num(num(a, 0, "math.pow", s)?.powf(num(a, 1, "math.pow", s)?))));
    b.add("floor", A1, |a, s| Ok(Value::Num(num(a, 0, "math.floor", s)?.floor())));
    b.add("ceil", A1, |a, s| Ok(Value::Num(num(a, 0, "math.ceil", s)?.ceil())));
    b.add("round", A1, |a, s| Ok(Value::Num(num(a, 0, "math.round", s)?.round())));
    b.add("trunc", A1, |a, s| Ok(Value::Num(num(a, 0, "math.trunc", s)?.trunc())));
    b.add("sign", A1, |a, s| Ok(Value::Num(num(a, 0, "math.sign", s)?.signum())));
    b.add("sin", A1, |a, s| Ok(Value::Num(num(a, 0, "math.sin", s)?.sin())));
    b.add("cos", A1, |a, s| Ok(Value::Num(num(a, 0, "math.cos", s)?.cos())));
    b.add("tan", A1, |a, s| Ok(Value::Num(num(a, 0, "math.tan", s)?.tan())));
    b.add("asin", A1, |a, s| Ok(Value::Num(num(a, 0, "math.asin", s)?.asin())));
    b.add("acos", A1, |a, s| Ok(Value::Num(num(a, 0, "math.acos", s)?.acos())));
    b.add("atan", A1, |a, s| Ok(Value::Num(num(a, 0, "math.atan", s)?.atan())));
    b.add("atan2", A2, |a, s| Ok(Value::Num(num(a, 0, "math.atan2", s)?.atan2(num(a, 1, "math.atan2", s)?))));
    b.add("exp", A1, |a, s| Ok(Value::Num(num(a, 0, "math.exp", s)?.exp())));
    b.add("ln", A1, |a, s| Ok(Value::Num(num(a, 0, "math.ln", s)?.ln())));
    b.add("log10", A1, |a, s| Ok(Value::Num(num(a, 0, "math.log10", s)?.log10())));
    b.add("log", A2, |a, s| Ok(Value::Num(num(a, 0, "math.log", s)?.log(num(a, 1, "math.log", s)?))));
    b.add("hypot", A2, |a, s| Ok(Value::Num(num(a, 0, "math.hypot", s)?.hypot(num(a, 1, "math.hypot", s)?))));
    b.add("degrees", A1, |a, s| Ok(Value::Num(num(a, 0, "math.degrees", s)?.to_degrees())));
    b.add("radians", A1, |a, s| Ok(Value::Num(num(a, 0, "math.radians", s)?.to_radians())));
    b.add("clamp", A3, |a, s| Ok(Value::Num(num(a, 0, "math.clamp", s)?
        .max(num(a, 1, "math.clamp", s)?).min(num(a, 2, "math.clamp", s)?))));
    b.add("min", Arity::AtLeast(1), |a, s| {
        let mut best = num(a, 0, "math.min", s)?;
        for i in 1..a.len() { best = best.min(num(a, i, "math.min", s)?); }
        Ok(Value::Num(best))
    });
    b.add("max", Arity::AtLeast(1), |a, s| {
        let mut best = num(a, 0, "math.max", s)?;
        for i in 1..a.len() { best = best.max(num(a, i, "math.max", s)?); }
        Ok(Value::Num(best))
    });
    b.val("pi", Value::Num(std::f64::consts::PI));
    b.val("e", Value::Num(std::f64::consts::E));
    b.val("tau", Value::Num(std::f64::consts::TAU));
    b.build()
}

fn pad(t: &str, w: usize, p: &str, left: bool) -> String {
    let len = t.chars().count();
    if len >= w || p.is_empty() { return t.to_string(); }
    let fill: String = p.chars().cycle().take(w - len).collect();
    if left { format!("{}{}", fill, t) } else { format!("{}{}", t, fill) }
}

fn text() -> Value {
    let mut b = Builder::new("text");
    b.add("length", A1, |a, s| Ok(Value::Num(txt(a, 0, "text.length", s)?.chars().count() as f64)));
    b.add("upper", A1, |a, s| Ok(Value::text(txt(a, 0, "text.upper", s)?.to_uppercase())));
    b.add("lower", A1, |a, s| Ok(Value::text(txt(a, 0, "text.lower", s)?.to_lowercase())));
    b.add("trim", A1, |a, s| Ok(Value::text(txt(a, 0, "text.trim", s)?.trim())));
    b.add("split", A2, |a, s| {
        let t = txt(a, 0, "text.split", s)?;
        let sep = txt(a, 1, "text.split", s)?;
        let parts: Vec<Value> = if sep.is_empty() {
            t.chars().map(|c| Value::text(c.to_string())).collect()
        } else { t.split(sep.as_str()).map(Value::text).collect() };
        Ok(Value::list(parts))
    });
    b.add("join", A2, |a, s| {
        let l = lst(a, 0, "text.join", s)?;
        let sep = txt(a, 1, "text.join", s)?;
        let mut parts = Vec::new();
        for v in l.borrow().iter() { parts.push(v.as_text("text.join", s)?); }
        Ok(Value::text(parts.join(&sep)))
    });
    b.add("replace", A3, |a, s| Ok(Value::text(txt(a, 0, "text.replace", s)?
        .replace(&txt(a, 1, "text.replace", s)?, &txt(a, 2, "text.replace", s)?))));
    b.add("contains", A2, |a, s| Ok(Value::Bool(txt(a, 0, "text.contains", s)?.contains(&txt(a, 1, "text.contains", s)?))));
    b.add("starts", A2, |a, s| Ok(Value::Bool(txt(a, 0, "text.starts", s)?.starts_with(&txt(a, 1, "text.starts", s)?))));
    b.add("ends", A2, |a, s| Ok(Value::Bool(txt(a, 0, "text.ends", s)?.ends_with(&txt(a, 1, "text.ends", s)?))));
    b.add("slice", Arity::Range(2, 3), |a, s| {
        let t = txt(a, 0, "text.slice", s)?;
        let chars: Vec<char> = t.chars().collect();
        let start = num(a, 1, "text.slice", s)?;
        let end = if a.len() > 2 { num(a, 2, "text.slice", s)? } else { chars.len() as f64 };
        let (x, y) = clamp_range(start, end, chars.len());
        Ok(Value::text(chars[x..y].iter().collect::<String>()))
    });
    b.add("find", A2, |a, s| {
        let t = txt(a, 0, "text.find", s)?;
        let needle = txt(a, 1, "text.find", s)?;
        Ok(Value::Num(match t.find(&needle) { Some(b) => t[..b].chars().count() as f64, None => -1.0 }))
    });
    b.add("repeat", A2, |a, s| {
        let t = txt(a, 0, "text.repeat", s)?;
        let n = idx(num(a, 1, "text.repeat", s)?, "text.repeat", s)?;
        if n > 100_000 { return Err(Error::new("text.repeat would make a very big text", s)); }
        Ok(Value::text(t.repeat(n)))
    });
    b.add("reverse", A1, |a, s| Ok(Value::text(txt(a, 0, "text.reverse", s)?.chars().rev().collect::<String>())));
    b.add("chars", A1, |a, s| Ok(Value::list(txt(a, 0, "text.chars", s)?.chars().map(|c| Value::text(c.to_string())).collect())));
    b.add("lines", A1, |a, s| Ok(Value::list(txt(a, 0, "text.lines", s)?.lines().map(Value::text).collect())));
    b.add("pad_left", A3, |a, s| Ok(Value::text(pad(&txt(a, 0, "text.pad_left", s)?,
        idx(num(a, 1, "text.pad_left", s)?, "text.pad_left", s)?, &txt(a, 2, "text.pad_left", s)?, true))));
    b.add("pad_right", A3, |a, s| Ok(Value::text(pad(&txt(a, 0, "text.pad_right", s)?,
        idx(num(a, 1, "text.pad_right", s)?, "text.pad_right", s)?, &txt(a, 2, "text.pad_right", s)?, false))));
    b.build()
}

fn list() -> Value {
    let mut b = Builder::new("list");
    b.add("length", A1, |a, s| Ok(Value::Num(lst(a, 0, "list.length", s)?.borrow().len() as f64)));
    b.add("is_empty", A1, |a, s| Ok(Value::Bool(lst(a, 0, "list.is_empty", s)?.borrow().is_empty())));
    b.add("push", A2, |a, s| {
        let l = lst(a, 0, "list.push", s)?;
        let v = arg(a, 1, s)?.clone();
        l.borrow_mut().push(v);
        Ok(Value::List(l.clone()))
    });
    b.add("pop", A1, |a, s| {
        let l = lst(a, 0, "list.pop", s)?;
        l.borrow_mut().pop().ok_or_else(|| Error::new("this list is empty, there is nothing to pop", s))
    });
    b.add("insert", A3, |a, s| {
        let l = lst(a, 0, "list.insert", s)?;
        let i = idx(num(a, 1, "list.insert", s)?, "list.insert", s)?;
        let v = arg(a, 2, s)?.clone();
        let mut items = l.borrow_mut();
        if i > items.len() { return Err(Error::new("that position is past the end of the list", s)); }
        items.insert(i, v);
        Ok(Value::List(l.clone()))
    });
    b.add("remove", A2, |a, s| {
        let l = lst(a, 0, "list.remove", s)?;
        let i = idx(num(a, 1, "list.remove", s)?, "list.remove", s)?;
        let mut items = l.borrow_mut();
        if i >= items.len() { return Err(Error::new("that position is not in the list", s)); }
        Ok(items.remove(i))
    });
    b.add("get", A2, |a, s| {
        let l = lst(a, 0, "list.get", s)?;
        let i = idx(num(a, 1, "list.get", s)?, "list.get", s)?;
        Ok(l.borrow().get(i).cloned().unwrap_or(Value::Nothing))
    });
    b.add("set", A3, |a, s| {
        let l = lst(a, 0, "list.set", s)?;
        let i = idx(num(a, 1, "list.set", s)?, "list.set", s)?;
        let v = arg(a, 2, s)?.clone();
        let mut items = l.borrow_mut();
        if i >= items.len() { return Err(Error::new("that position is not in the list", s)); }
        items[i] = v;
        Ok(Value::List(l.clone()))
    });
    b.add("slice", Arity::Range(2, 3), |a, s| {
        let l = lst(a, 0, "list.slice", s)?;
        let items = l.borrow();
        let start = num(a, 1, "list.slice", s)?;
        let end = if a.len() > 2 { num(a, 2, "list.slice", s)? } else { items.len() as f64 };
        let (x, y) = clamp_range(start, end, items.len());
        Ok(Value::list(items[x..y].to_vec()))
    });
    b.add("contains", A2, |a, s| {
        let l = lst(a, 0, "list.contains", s)?;
        let v = arg(a, 1, s)?;
        Ok(Value::Bool(l.borrow().iter().any(|x| crate::value::equals(x, v))))
    });
    b.add("count", A2, |a, s| {
        let l = lst(a, 0, "list.count", s)?;
        let v = arg(a, 1, s)?;
        Ok(Value::Num(l.borrow().iter().filter(|x| crate::value::equals(x, v)).count() as f64))
    });
    b.add("find", A2, |a, s| {
        let l = lst(a, 0, "list.find", s)?;
        let v = arg(a, 1, s)?;
        Ok(Value::Num(match l.borrow().iter().position(|x| crate::value::equals(x, v)) {
            Some(i) => i as f64, None => -1.0,
        }))
    });
    b.add("reverse", A1, |a, s| {
        let l = lst(a, 0, "list.reverse", s)?;
        let mut v = l.borrow().clone();
        v.reverse();
        Ok(Value::list(v))
    });
    b.add("sort", A1, |a, s| {
        let l = lst(a, 0, "list.sort", s)?;
        let mut v = l.borrow().clone();
        use std::cmp::Ordering as O;
        if v.iter().all(|x| matches!(x, Value::Num(_))) {
            v.sort_by(|x, y| match (x, y) {
                (Value::Num(p), Value::Num(q)) => p.partial_cmp(q).unwrap_or(O::Equal),
                _ => O::Equal,
            });
        } else if v.iter().all(|x| matches!(x, Value::Text(_))) {
            v.sort_by(|x, y| match (x, y) {
                (Value::Text(p), Value::Text(q)) => p.cmp(q),
                _ => O::Equal,
            });
        } else {
            return Err(Error::new("list.sort needs a list of only numbs or only texts", s)
                .with_hint("make every item the same kind first"));
        }
        Ok(Value::list(v))
    });
    b.add("range", Arity::Range(1, 3), |a, s| {
        let start = if a.len() > 1 { num(a, 0, "list.range", s)? } else { 0.0 };
        let end = if a.len() > 1 { num(a, 1, "list.range", s)? } else { num(a, 0, "list.range", s)? };
        let step = if a.len() > 2 { num(a, 2, "list.range", s)? } else { 1.0 };
        if step == 0.0 { return Err(Error::new("step cannot be numb(0)", s)); }
        let mut out = Vec::new();
        let mut x = start;
        while (step > 0.0 && x < end) || (step < 0.0 && x > end) {
            out.push(Value::Num(x));
            x += step;
            if out.len() > 1_000_000 { return Err(Error::new("list.range would make a very big list", s)); }
        }
        Ok(Value::list(out))
    });
    b.add("sum", A1, |a, s| {
        let l = lst(a, 0, "list.sum", s)?;
        let mut t = 0.0;
        for v in l.borrow().iter() { t += v.as_num("list.sum", s)?; }
        Ok(Value::Num(t))
    });
    b.add("min", A1, |a, s| {
        let l = lst(a, 0, "list.min", s)?;
        let items = l.borrow();
        if items.is_empty() { return Err(Error::new("this list is empty", s)); }
        let mut best = items[0].as_num("list.min", s)?;
        for v in items.iter() { best = best.min(v.as_num("list.min", s)?); }
        Ok(Value::Num(best))
    });
    b.add("max", A1, |a, s| {
        let l = lst(a, 0, "list.max", s)?;
        let items = l.borrow();
        if items.is_empty() { return Err(Error::new("this list is empty", s)); }
        let mut best = items[0].as_num("list.max", s)?;
        for v in items.iter() { best = best.max(v.as_num("list.max", s)?); }
        Ok(Value::Num(best))
    });
    b.add("unique", A1, |a, s| {
        let l = lst(a, 0, "list.unique", s)?;
        let mut out: Vec<Value> = Vec::new();
        for v in l.borrow().iter() {
            if !out.iter().any(|x| crate::value::equals(x, v)) { out.push(v.clone()); }
        }
        Ok(Value::list(out))
    });
    b.add("concat", A2, |a, s| {
        let x = lst(a, 0, "list.concat", s)?;
        let y = lst(a, 1, "list.concat", s)?;
        let mut o = x.borrow().clone();
        o.extend(y.borrow().iter().cloned());
        Ok(Value::list(o))
    });
    b.add("first", A1, |a, s| Ok(lst(a, 0, "list.first", s)?.borrow().first().cloned().unwrap_or(Value::Nothing)));
    b.add("last", A1, |a, s| Ok(lst(a, 0, "list.last", s)?.borrow().last().cloned().unwrap_or(Value::Nothing)));
    b.build()
}

fn map() -> Value {
    let mut b = Builder::new("map");
    b.add("length", A1, |a, s| Ok(Value::Num(mp(a, 0, "map.length", s)?.borrow().len() as f64)));
    b.add("keys", A1, |a, s| Ok(Value::list(mp(a, 0, "map.keys", s)?.borrow().keys().map(Value::text).collect())));
    b.add("values", A1, |a, s| Ok(Value::list(mp(a, 0, "map.values", s)?.borrow().values().cloned().collect())));
    b.add("has", A2, |a, s| Ok(Value::Bool(mp(a, 0, "map.has", s)?.borrow().contains_key(&txt(a, 1, "map.has", s)?))));
    b.add("get", Arity::Range(2, 3), |a, s| {
        let m = mp(a, 0, "map.get", s)?;
        let k = txt(a, 1, "map.get", s)?;
        let d = if a.len() > 2 { arg(a, 2, s)?.clone() } else { Value::Nothing };
        Ok(m.borrow().get(&k).cloned().unwrap_or(d))
    });
    b.add("set", A3, |a, s| {
        let m = mp(a, 0, "map.set", s)?;
        let k = txt(a, 1, "map.set", s)?;
        let v = arg(a, 2, s)?.clone();
        m.borrow_mut().insert(k, v);
        Ok(Value::Map(m.clone()))
    });
    b.add("remove", A2, |a, s| {
        let m = mp(a, 0, "map.remove", s)?;
        let k = txt(a, 1, "map.remove", s)?;
        Ok(m.borrow_mut().remove(&k).unwrap_or(Value::Nothing))
    });
    b.add("merge", A2, |a, s| {
        let x = mp(a, 0, "map.merge", s)?;
        let y = mp(a, 1, "map.merge", s)?;
        let mut o = x.borrow().clone();
        for (k, v) in y.borrow().iter() { o.insert(k.clone(), v.clone()); }
        Ok(Value::map(o))
    });
    b.add("pairs", A1, |a, s| {
        let m = mp(a, 0, "map.pairs", s)?;
        Ok(Value::list(m.borrow().iter().map(|(k, v)| Value::list(vec![Value::text(k), v.clone()])).collect()))
    });
    b.build()
}

fn convert() -> Value {
    let mut b = Builder::new("convert");
    b.add("text", A1, |a, s| Ok(Value::text(arg(a, 0, s)?.display())));
    b.add("numb", A1, |a, s| match arg(a, 0, s)? {
        Value::Num(n) => Ok(Value::Num(*n)),
        Value::Bool(v) => Ok(Value::Num(if *v { 1.0 } else { 0.0 })),
        Value::Text(t) => t.trim().parse::<f64>().map(Value::Num).map_err(|_| {
            Error::new(format!("`{}` is not a numb I can read", t), s).with_hint("text must look like 12 or 3.5")
        }),
        other => Err(Error::new(format!("I cannot turn {} into a numb", other.type_name()), s)),
    });
    b.add("bool", A1, |a, s| match arg(a, 0, s)? {
        Value::Bool(v) => Ok(Value::Bool(*v)),
        Value::Num(n) => Ok(Value::Bool(*n != 0.0)),
        Value::Text(t) => match t.trim().to_lowercase().as_str() {
            "y" | "yes" | "true" | "tru(y)" => Ok(Value::Bool(true)),
            "n" | "no" | "false" | "fal(n)" => Ok(Value::Bool(false)),
            _ => Err(Error::new(format!("`{}` is not a yes or no answer", t), s)),
        },
        other => Err(Error::new(format!("I cannot turn {} into a bool", other.type_name()), s)),
    });
    b.add("int", A1, |a, s| Ok(Value::Num(num(a, 0, "convert.int", s)?.trunc())));
    b.add("list", A1, |a, s| match arg(a, 0, s)? {
        Value::List(l) => Ok(Value::List(l.clone())),
        Value::Text(t) => Ok(Value::list(t.chars().map(|c| Value::text(c.to_string())).collect())),
        Value::Map(m) => Ok(Value::list(m.borrow().iter()
            .map(|(k, v)| Value::list(vec![Value::text(k), v.clone()])).collect())),
        other => Err(Error::new(format!("I cannot turn {} into a list", other.type_name()), s)),
    });
    b.add("type", A1, |a, s| Ok(Value::text(arg(a, 0, s)?.type_name())));
    b.add("is_numb", A1, |a, s| Ok(Value::Bool(matches!(arg(a, 0, s)?, Value::Num(_)))));
    b.add("is_text", A1, |a, s| Ok(Value::Bool(matches!(arg(a, 0, s)?, Value::Text(_)))));
    b.add("is_bool", A1, |a, s| Ok(Value::Bool(matches!(arg(a, 0, s)?, Value::Bool(_)))));
    b.add("is_list", A1, |a, s| Ok(Value::Bool(matches!(arg(a, 0, s)?, Value::List(_)))));
    b.add("is_map", A1, |a, s| Ok(Value::Bool(matches!(arg(a, 0, s)?, Value::Map(_)))));
    b.add("is_nul", A1, |a, s| Ok(Value::Bool(matches!(arg(a, 0, s)?, Value::Nothing))));
    b.build()
}

fn now_secs() -> f64 {
    #[cfg(not(target_arch = "wasm32"))]
    { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) }
    #[cfg(target_arch = "wasm32")]
    { 0.0 }
}    

fn time() -> Value {
    let mut b = Builder::new("time");
    b.add("now", A0, |_a, _s| Ok(Value::Num(now_secs())));
    b.add("ms", A0, |_a, _s| Ok(Value::Num(now_secs() * 1000.0)));
    b.add("sleep", A1, |a, s| {
        let ms = num(a, 0, "time.sleep", s)?;
        if ms < 0.0 || !ms.is_finite() {
            return Err(Error::new("time.sleep needs a positive numb of milliseconds", s));
        }
        let _ = ms;
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::sleep(std::time::Duration::from_millis(ms as u64));
        Ok(Value::Nothing)
    });
    b.add("since", A1, |a, s| Ok(Value::Num(now_secs() - num(a, 0, "time.since", s)?)));
    b.build()
}

fn file() -> Value {
    let mut b = Builder::new("file");
    b.add("read", A1, |a, s| {
        let p = txt(a, 0, "file.read", s)?;
        std::fs::read_to_string(&p).map(Value::text)
            .map_err(|e| Error::new(format!("I could not read `{}`: {}", p, e), s))
    });
    b.add("write", A2, |a, s| {
        let p = txt(a, 0, "file.write", s)?;
        let t = txt(a, 1, "file.write", s)?;
        std::fs::write(&p, t).map(|_| Value::Nothing)
            .map_err(|e| Error::new(format!("I could not write `{}`: {}", p, e), s))
    });
    b.add("append", A2, |a, s| {
        use std::io::Write;
        let p = txt(a, 0, "file.append", s)?;
        let t = txt(a, 1, "file.append", s)?;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&p)
            .map_err(|e| Error::new(format!("I could not open `{}`: {}", p, e), s))?;
        f.write_all(t.as_bytes()).map(|_| Value::Nothing)
            .map_err(|e| Error::new(format!("I could not write `{}`: {}", p, e), s))
    });
    b.add("exists", A1, |a, s| Ok(Value::Bool(std::path::Path::new(&txt(a, 0, "file.exists", s)?).exists())));
    b.add("delete", A1, |a, s| {
        let p = txt(a, 0, "file.delete", s)?;
        std::fs::remove_file(&p).map(|_| Value::Nothing)
            .map_err(|e| Error::new(format!("I could not delete `{}`: {}", p, e), s))
    });
    b.add("lines", A1, |a, s| {
        let p = txt(a, 0, "file.lines", s)?;
        let t = std::fs::read_to_string(&p)
            .map_err(|e| Error::new(format!("I could not read `{}`: {}", p, e), s))?;
        Ok(Value::list(t.lines().map(Value::text).collect()))
    });
    b.add("entries", A1, |a, s| {
        let p = txt(a, 0, "file.entries", s)?;
        let rd = std::fs::read_dir(&p)
            .map_err(|e| Error::new(format!("I could not open folder `{}`: {}", p, e), s))?;
        let mut names = Vec::new();
        for e in rd.flatten() { names.push(e.file_name().to_string_lossy().to_string()); }
        names.sort();
        Ok(Value::list(names.into_iter().map(Value::text).collect()))
    });
    b.add("make_dir", A1, |a, s| {
        let p = txt(a, 0, "file.make_dir", s)?;
        std::fs::create_dir_all(&p).map(|_| Value::Nothing)
            .map_err(|e| Error::new(format!("I could not create folder `{}`: {}", p, e), s))
    });
    b.add("size", A1, |a, s| {
        let p = txt(a, 0, "file.size", s)?;
        let m = std::fs::metadata(&p)
            .map_err(|e| Error::new(format!("I could not measure `{}`: {}", p, e), s))?;
        Ok(Value::Num(m.len() as f64))
    });
    b.build()
}

fn random() -> Value {
    let mut b = Builder::new("random");
    b.add("float", A0, |_a, _s| Ok(Value::Num(next_f64())));
    b.add("between", A2, |a, s| {
        let lo = num(a, 0, "random.between", s)?;
        let hi = num(a, 1, "random.between", s)?;
        if hi < lo { return Err(Error::new("the first numb must be the smaller one", s)); }
        let span = (hi - lo).floor() + 1.0;
        Ok(Value::Num(lo.floor() + (next_f64() * span).floor()))
    });
    b.add("pick", A1, |a, s| {
        let l = lst(a, 0, "random.pick", s)?;
        let items = l.borrow();
        if items.is_empty() { return Err(Error::new("this list is empty", s)); }
        let i = (next_f64() * items.len() as f64) as usize;
        Ok(items[i.min(items.len() - 1)].clone())
    });
    b.add("shuffle", A1, |a, s| {
        let l = lst(a, 0, "random.shuffle", s)?;
        let mut v = l.borrow().clone();
        for i in (1..v.len()).rev() {
            let j = (next_f64() * (i as f64 + 1.0)) as usize;
            v.swap(i, j.min(i));
        }
        Ok(Value::list(v))
    });
    b.add("seed", A1, |a, s| {
        let n = num(a, 0, "random.seed", s)?;
        RNG.store((n as u64) | 1, Ordering::Relaxed);
        Ok(Value::Nothing)
    });
    b.build()
}

fn sys() -> Value {
    let mut b = Builder::new("sys");
    b.add("args", A0, |_a, _s| Ok(Value::list(ARGS.with(|x| x.borrow().iter().map(Value::text).collect()))));
    b.add("env", A1, |a, s| {
        let k = txt(a, 0, "sys.env", s)?;
        Ok(match std::env::var(&k) { Ok(v) => Value::text(v), Err(_) => Value::Nothing })
    });
    b.add("exit", A1, |a, s| { let c = num(a, 0, "sys.exit", s)?; std::process::exit(c as i32) });
    b.add("platform", A0, |_a, _s| Ok(Value::text(std::env::consts::OS)));
    b.add("version", A0, |_a, _s| Ok(Value::text(env!("CARGO_PKG_VERSION"))));
    b.add("cwd", A0, |_a, s| std::env::current_dir().map(|p| Value::text(p.display().to_string()))
        .map_err(|e| Error::new(format!("I could not read the current folder: {}", e), s)));
    b.add("modules", A0, |_a, _s| {
        let mut v: Vec<Value> = module_names().into_iter().map(Value::text).collect();
        for n in crate::native::names() { v.push(Value::text(format!("rust.{}", n))); }
        Ok(Value::list(v))
    });
    b.build()
}

// ------------------------------- JSON --------------------------------------

fn json() -> Value {
    let mut b = Builder::new("json");
    b.add("parse", A1, |a, s| json_to_value(&txt(a, 0, "json.parse", s)?, s));
    b.add("stringify", Arity::Range(1, 2), |a, s| {
        let pretty = if a.len() > 1 { arg(a, 1, s)?.as_bool("json.stringify", s)? } else { false };
        let mut out = String::new();
        jdump(arg(a, 0, s)?, pretty, 0, &mut out, s)?;
        Ok(Value::text(out))
    });
    b.build()
}

/// Public helpers - also used by the Python / Node bridges.
pub fn json_to_value(text: &str, span: Span) -> Result<Value, Error> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    let v = jvalue(&chars, &mut i, span)?;
    jws(&chars, &mut i);
    if i != chars.len() { return Err(Error::new("there is extra text after the json value", span)); }
    Ok(v)
}

pub fn value_to_json(v: &Value, span: Span) -> Result<String, Error> {
    let mut out = String::new();
    jdump(v, false, 0, &mut out, span)?;
    Ok(out)
}

fn jws(c: &[char], i: &mut usize) { while *i < c.len() && c[*i].is_whitespace() { *i += 1; } }
fn jerr(s: Span) -> Error {
    Error::new("this is not valid json", s).with_hint("json looks like {\"name\": \"Ada\", \"age\": 36}")
}

fn jvalue(c: &[char], i: &mut usize, s: Span) -> Result<Value, Error> {
    jws(c, i);
    if *i >= c.len() { return Err(jerr(s)); }
    match c[*i] {
        '{' => {
            *i += 1;
            let mut m = BTreeMap::new();
            jws(c, i);
            if *i < c.len() && c[*i] == '}' { *i += 1; return Ok(Value::map(m)); }
            loop {
                jws(c, i);
                let k = jstring(c, i, s)?;
                jws(c, i);
                if *i >= c.len() || c[*i] != ':' { return Err(jerr(s)); }
                *i += 1;
                let v = jvalue(c, i, s)?;
                m.insert(k, v);
                jws(c, i);
                if *i < c.len() && c[*i] == ',' { *i += 1; continue; }
                if *i < c.len() && c[*i] == '}' { *i += 1; break; }
                return Err(jerr(s));
            }
            Ok(Value::map(m))
        }
        '[' => {
            *i += 1;
            let mut out = Vec::new();
            jws(c, i);
            if *i < c.len() && c[*i] == ']' { *i += 1; return Ok(Value::list(out)); }
            loop {
                out.push(jvalue(c, i, s)?);
                jws(c, i);
                if *i < c.len() && c[*i] == ',' { *i += 1; continue; }
                if *i < c.len() && c[*i] == ']' { *i += 1; break; }
                return Err(jerr(s));
            }
            Ok(Value::list(out))
        }
        '"' => Ok(Value::text(jstring(c, i, s)?)),
        't' => { if c[*i..].starts_with(&['t', 'r', 'u', 'e']) { *i += 4; Ok(Value::Bool(true)) } else { Err(jerr(s)) } }
        'f' => { if c[*i..].starts_with(&['f', 'a', 'l', 's', 'e']) { *i += 5; Ok(Value::Bool(false)) } else { Err(jerr(s)) } }
        'n' => { if c[*i..].starts_with(&['n', 'u', 'l', 'l']) { *i += 4; Ok(Value::Nothing) } else { Err(jerr(s)) } }
        _ => {
            let start = *i;
            while *i < c.len() && (c[*i].is_ascii_digit() || "+-.eE".contains(c[*i])) { *i += 1; }
            if start == *i { return Err(jerr(s)); }
            let raw: String = c[start..*i].iter().collect();
            raw.parse::<f64>().map(Value::Num).map_err(|_| jerr(s))
        }
    }
}

fn jstring(c: &[char], i: &mut usize, s: Span) -> Result<String, Error> {
    jws(c, i);
    if *i >= c.len() || c[*i] != '"' { return Err(jerr(s)); }
    *i += 1;
    let mut out = String::new();
    while *i < c.len() {
        let ch = c[*i];
        *i += 1;
        if ch == '"' { return Ok(out); }
        if ch == '\\' {
            if *i >= c.len() { return Err(jerr(s)); }
            let e = c[*i];
            *i += 1;
            match e {
                'n' => out.push('\n'), 't' => out.push('\t'), 'r' => out.push('\r'),
                'b' => out.push('\u{8}'), 'f' => out.push('\u{c}'),
                '"' => out.push('"'), '\\' => out.push('\\'), '/' => out.push('/'),
                'u' => {
                    if *i + 4 > c.len() { return Err(jerr(s)); }
                    let hex: String = c[*i..*i + 4].iter().collect();
                    *i += 4;
                    let n = u32::from_str_radix(&hex, 16).map_err(|_| jerr(s))?;
                    out.push(char::from_u32(n).unwrap_or('\u{fffd}'));
                }
                _ => return Err(jerr(s)),
            }
            continue;
        }
        out.push(ch);
    }
    Err(jerr(s))
}

fn jquote(t: &str, out: &mut String) {
    out.push('"');
    for c in t.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn jdump(v: &Value, pretty: bool, depth: usize, out: &mut String, s: Span) -> Result<(), Error> {
    if depth > 64 { return Err(Error::new("this value is nested too deeply for json", s)); }
    let pad = if pretty { "  ".repeat(depth + 1) } else { String::new() };
    let endpad = if pretty { "  ".repeat(depth) } else { String::new() };
    let nl = if pretty { "\n" } else { "" };
    match v {
        Value::Num(n) => {
            if n.is_finite() { out.push_str(&fmt_num(*n)); } else { out.push_str("null"); }
        }
        Value::Text(t) => jquote(t, out),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Nothing => out.push_str("null"),
        Value::List(l) => {
            out.push('[');
            let items = l.borrow();
            for (i, item) in items.iter().enumerate() {
                if i > 0 { out.push(','); }
                out.push_str(nl);
                out.push_str(&pad);
                jdump(item, pretty, depth + 1, out, s)?;
            }
            if !items.is_empty() { out.push_str(nl); out.push_str(&endpad); }
            out.push(']');
        }
        Value::Map(m) => {
            out.push('{');
            let items = m.borrow();
            for (i, (k, item)) in items.iter().enumerate() {
                if i > 0 { out.push(','); }
                out.push_str(nl);
                out.push_str(&pad);
                jquote(k, out);
                out.push(':');
                if pretty { out.push(' '); }
                jdump(item, pretty, depth + 1, out, s)?;
            }
            if !items.is_empty() { out.push_str(nl); out.push_str(&endpad); }
            out.push('}');
        }
        other => return Err(Error::new(format!("I cannot write {} as json", other.type_name()), s)),
    }
    Ok(())
}

fn chan_id(a: &[Value], i: usize, s: Span) -> Result<u64, Error> {
    let n = num(a, i, "a channel", s)?;
    if n < 0.0 || n.fract() != 0.0 || !n.is_finite() {
        return Err(Error::new("a channel is a whole numb from call task.channel()", s));
    }
    Ok(n as u64)
}

fn task() -> Value {
    let mut b = Builder::new("task");
    b.add("channel", A0, |_a, _s| Ok(Value::Num(crate::task::channel() as f64)));
    b.add("send", A2, |a, s| {
        let id = chan_id(a, 0, s)?;
        crate::task::send(id, arg(a, 1, s)?).map_err(|e| Error::new(e, s))?;
        Ok(Value::Nothing)
    });
    b.add("recv", A1, |a, s| {
        let id = chan_id(a, 0, s)?;
        crate::task::recv(id).map_err(|e| Error::new(e, s))
    });
    b.add("try_recv", A1, |a, s| {
        let id = chan_id(a, 0, s)?;
        crate::task::try_recv(id).map_err(|e| Error::new(e, s))
    });
    b.add("close", A1, |a, s| {
        let id = chan_id(a, 0, s)?;
        crate::task::close(id);
        Ok(Value::Nothing)
    });
    b.add("is_closed", A1, |a, s| {
        let id = chan_id(a, 0, s)?;
        Ok(Value::Bool(crate::task::is_closed(id)))
    });
    b.add("len", A1, |a, s| {
        let id = chan_id(a, 0, s)?;
        Ok(Value::Num(crate::task::len(id) as f64))
    });
    b.add("spawn", A2, |a, s| {
        let name = txt(a, 0, "task.spawn", s)?;
        let args = lst(a, 1, "task.spawn", s)?;
        let vals: Vec<Value> = args.borrow().clone();
        let id = crate::task::spawn(&name, &vals).map_err(|e| Error::new(e, s))?;
        Ok(Value::Num(id as f64))
    });
       b.add("join", A1, |a, s| {
        let id = num(a, 0, "task.join", s)? as u64;
        Ok(Value::Bool(crate::task::join(id).map_err(|e| Error::new(e, s))?))
    });
    b.build()
} 
