//! Runtime for AOT-compiled Hydrav. Mirrors interpreter semantics exactly.
use std::collections::BTreeMap;
use std::io::Write;
use crate::diagnostics::Span;
use crate::value::{Env, EnvRef, Value};
use std::cell::RefCell;

thread_local! {
    static CAPTURE: RefCell<Option<String>> = RefCell::new(None);
}

pub fn start_capture() { CAPTURE.with(|c| *c.borrow_mut() = Some(String::new())); }
pub fn take_output() -> String { CAPTURE.with(|c| c.borrow_mut().take().unwrap_or_default()) }

fn emit(s: &str) {
    CAPTURE.with(|c| {
        let mut b = c.borrow_mut();
        if let Some(buf) = b.as_mut() {
            buf.push_str(s);
        } else {
            print!("{}", s);
            let _ = std::io::stdout().flush();
        }
    });
}

pub use crate::value::{Env as EnvT, EnvRef as EnvRefT, Value as ValueT};

pub type Rt<T> = Result<T, String>;

fn sp() -> Span { Span::new(0, 0) }
fn err(e: crate::diagnostics::Error) -> String { e.message }

// ---- constructors ----
pub fn num(v: f64) -> Value { Value::Num(v) }
pub fn text(s: &str) -> Value { Value::text(s) }
pub fn bool_(b: bool) -> Value { Value::Bool(b) }
pub fn nothing() -> Value { Value::Nothing }
pub fn list(v: Vec<Value>) -> Value { Value::list(v) }
pub fn map(pairs: Vec<(Value, Value)>) -> Rt<Value> {
    let mut m = BTreeMap::new();
    for (k, v) in pairs {
        let key = k.as_text("a map key", sp()).map_err(err)?;
        m.insert(key, v);
    }
    Ok(Value::map(m))
}

// ---- env ----
pub fn env_new() -> EnvRef { Env::new(None) }
pub fn env_child(parent: &EnvRef) -> EnvRef { Env::new(Some(parent.clone())) }
pub fn get(env: &EnvRef, name: &str) -> Rt<Value> {
    env.borrow().get(name).ok_or_else(|| format!("I do not know `{}`", name))
}
pub fn set(env: &EnvRef, name: &str, v: Value) { env.borrow_mut().assign(name, v); }
pub fn define(env: &EnvRef, name: &str, v: Value) { env.borrow_mut().define(name, v); }

// ---- type coercions ----
pub fn as_num(v: &Value, ctx: &str) -> Rt<f64> { v.as_num(ctx, sp()).map_err(err) }
pub fn as_text(v: &Value, ctx: &str) -> Rt<String> { v.as_text(ctx, sp()).map_err(err) }
pub fn as_bool(v: &Value, ctx: &str) -> Rt<bool> { v.as_bool(ctx, sp()).map_err(err) }

// ---- arithmetic ----
pub fn add(a: &Value, b: &Value) -> Rt<Value> { Ok(Value::Num(as_num(a, "plus")? + as_num(b, "plus")?)) }
pub fn sub(a: &Value, b: &Value) -> Rt<Value> { Ok(Value::Num(as_num(a, "minus")? - as_num(b, "minus")?)) }
pub fn mul(a: &Value, b: &Value) -> Rt<Value> { Ok(Value::Num(as_num(a, "multiply")? * as_num(b, "multiply")?)) }
pub fn div(a: &Value, b: &Value) -> Rt<Value> {
    let x = as_num(a, "divided by")?;
    let y = as_num(b, "divided by")?;
    if y == 0.0 { return Err("you cannot use divided by with numb(0)".into()); }
    Ok(Value::Num(x / y))
}
pub fn rem(a: &Value, b: &Value) -> Rt<Value> {
    let x = as_num(a, "remainder of")?;
    let y = as_num(b, "remainder of")?;
    if y == 0.0 { return Err("you cannot use remainder of with numb(0)".into()); }
    Ok(Value::Num(x % y))
}
pub fn concat(a: &Value, b: &Value) -> Rt<Value> {
    Ok(Value::text(format!("{}{}", as_text(a, "joined with")?, as_text(b, "joined with")?)))
}

// ---- comparison ----
pub fn eq(a: &Value, b: &Value) -> Value { Value::Bool(crate::value::equals(a, b)) }
pub fn ne(a: &Value, b: &Value) -> Value { Value::Bool(!crate::value::equals(a, b)) }
fn cmp(a: &Value, b: &Value, ctx: &str) -> Rt<std::cmp::Ordering> {
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => x.partial_cmp(y)
            .ok_or_else(|| "these numbers cannot be compared".to_string()),
        (Value::Text(x), Value::Text(y)) => Ok(x.cmp(y)),
        _ => Err(format!("{} can only compare two numbs or two texts, but got {} and {}",
            ctx, a.type_name(), b.type_name())),
    }
}
pub fn gt(a: &Value, b: &Value) -> Rt<Value> { Ok(Value::Bool(cmp(a, b, "is bigger than")? == std::cmp::Ordering::Greater)) }
pub fn lt(a: &Value, b: &Value) -> Rt<Value> { Ok(Value::Bool(cmp(a, b, "is smaller than")? == std::cmp::Ordering::Less)) }
pub fn ge(a: &Value, b: &Value) -> Rt<Value> { Ok(Value::Bool(cmp(a, b, "is at least")? != std::cmp::Ordering::Less)) }
pub fn le(a: &Value, b: &Value) -> Rt<Value> { Ok(Value::Bool(cmp(a, b, "is at most")? != std::cmp::Ordering::Greater)) }
pub fn neg(a: &Value) -> Rt<Value> { Ok(Value::Num(-as_num(a, "minus in front of a value")?)) }
pub fn not_(a: &Value) -> Rt<Value> { Ok(Value::Bool(!as_bool(a, "not")?)) }

// ---- indexing ----
fn want_index(v: &Value) -> Rt<usize> {
    let n = as_num(v, "an item position")?;
    if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
        return Err("an item position must be a whole numb like numb(0)".into());
    }
    Ok(n as usize)
}
pub fn index(target: &Value, idx: &Value) -> Rt<Value> {
    match target {
        Value::List(l) => {
            let i = want_index(idx)?;
            let b = l.borrow();
            b.get(i).cloned().ok_or_else(|| format!("this list has {} items, so there is no item numb({})", b.len(), i))
        }
        Value::Map(m) => {
            let k = as_text(idx, "a map key")?;
            let b = m.borrow();
            b.get(&k).cloned().ok_or_else(|| format!("this map has no key \"{}\"", k))
        }
        Value::Text(t) => {
            let i = want_index(idx)?;
            t.chars().nth(i).map(|c| Value::text(c.to_string()))
                .ok_or_else(|| format!("this text has {} letters, so there is no letter numb({})", t.chars().count(), i))
        }
        other => Err(format!("I cannot take an item out of {}", other.type_name())),
    }
}
pub fn set_index(target: &Value, idx: &Value, v: Value) -> Rt<()> {
    match target {
        Value::List(l) => {
            let i = want_index(idx)?;
            let mut b = l.borrow_mut();
            if i >= b.len() { return Err(format!("this list has {} items, so there is no item numb({})", b.len(), i)); }
            b[i] = v;
            Ok(())
        }
        Value::Map(m) => {
            let k = as_text(idx, "a map key")?;
            m.borrow_mut().insert(k, v);
            Ok(())
        }
        other => Err(format!("I cannot put a value inside {}", other.type_name())),
    }
}

// ---- I/O ----
pub fn show(v: &Value) -> Rt<()> { emit(&format!("{}\n", v.display())); Ok(()) }
pub fn ask(prompt: &Value) -> Rt<Value> {
    emit(&prompt.display());
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)
        .map_err(|e| format!("I could not read the answer: {}", e))?;
    while line.ends_with('\n') || line.ends_with('\r') { line.pop(); }
    Ok(Value::text(line))
}

// ---- builtins (identical to interpreter: same functions) ----
pub fn call_builtin(module: &str, func: &str, args: &[Value]) -> Rt<Value> {
    let modules = crate::stdlib::builtin_modules();
    let m = modules.get(module).ok_or_else(|| format!("I do not know a library named `{}`", module))?;
    if let Value::Module(mod_) = m {
        let f = mod_.items.get(func).ok_or_else(|| format!("`{}` has no function named `{}`", module, func))?;
        if let Value::Native(n) = f {
            n.arity.check(args.len(), &n.name, sp()).map_err(err)?;
            (n.f)(args, sp()).map_err(err)
        } else {
            Err(format!("`{}` is not a function", func))
        }
    } else {
        Err(format!("`{}` is not a library", module))
    }
}