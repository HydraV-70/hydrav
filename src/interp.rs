//! The tree-walking interpreter: this is what actually runs a `.hv` program.
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::rc::Rc;

use crate::ast::*;
use crate::diagnostics::{Error, Span};
use crate::value::*;
use crate::{bridge, check, native, parser, stdlib};

pub enum Flow { Next, Return(Value), Stop, Skip }

pub struct Interp {
    pub globals: EnvRef,
    pub modules: BTreeMap<String, Value>,
    pub bridges: bridge::Pool,
    pub out: Box<dyn Write>,
    pub input: Box<dyn BufRead>,
    pub script_args: Vec<String>,
    pub base_dir: PathBuf,
    pub max_steps: u64,
    pub debug: Option<std::rc::Rc<crate::debug::Hook>>,
    steps: u64,
    depth: usize,
    stack: Vec<String>,
    loaded: BTreeMap<PathBuf, Value>,
}

fn op_name(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "plus", BinOp::Sub => "minus", BinOp::Mul => "multiply",
        BinOp::Div => "divided by", BinOp::Rem => "remainder of", BinOp::Concat => "joined with",
        BinOp::Eq => "is equal to", BinOp::Ne => "is not equal to", BinOp::Gt => "is bigger than",
        BinOp::Lt => "is smaller than", BinOp::Ge => "is at least", BinOp::Le => "is at most",
        BinOp::And => "and also", BinOp::Or => "or else",
    }
}

impl Interp {
    pub fn new() -> Interp {
        Interp::with_io(Box::new(std::io::stdout()), Box::new(std::io::BufReader::new(std::io::stdin())))
    }
    pub fn with_io(out: Box<dyn Write>, input: Box<dyn BufRead>) -> Interp {
        Interp {
            globals: Env::new(None),
            modules: stdlib::builtin_modules(),
            bridges: bridge::Pool::new(bridge::default_dir()),
            out, input,
            script_args: Vec::new(),
            base_dir: PathBuf::from("."),
            max_steps: 0, steps: 0, depth: 0,
            stack: Vec::new(), loaded: BTreeMap::new(),
            debug: None,
        }
    }
    pub fn run(&mut self, program: &[Stmt]) -> Result<(), Error> {
        stdlib::set_args(self.script_args.clone());
        let g = self.globals.clone();
        self.block(program, &g)?;
        Ok(())
    }
    pub fn block(&mut self, stmts: &[Stmt], env: &EnvRef) -> Result<Flow, Error> {
        for s in stmts {
            match self.stmt(s, env)? { Flow::Next => {} other => return Ok(other) }
        }
        Ok(Flow::Next)
    }

    fn stmt(&mut self, s: &Stmt, env: &EnvRef) -> Result<Flow, Error> {
        self.steps += 1;
        if self.max_steps > 0 && self.steps > self.max_steps {
            return Err(Error::new("this program ran for too many steps", s.span)
                .with_hint("a conloop may never end - check its condition"));
        }
                let hook = self.debug.clone();
        if let Some(h) = hook { h.on_stmt(s.span, &self.stack, env); }
        
        let span = s.span;
        match &s.kind {
            StmtKind::Let { name, value } => {
                let v = self.eval(value, env)?;
                env.borrow_mut().assign(name, v);
            }
            StmtKind::Set { target, value } => {
                let v = self.eval(value, env)?;
                match &target.kind {
                    ExprKind::Var(n) => env.borrow_mut().assign(n, v),
                    ExprKind::Index { target: t, index: i } => {
                        let container = self.eval(t, env)?;
                        let ix = self.eval(i, env)?;
                        match container {
                            Value::List(l) => {
                                let k = self.want_index(&ix, target.span)?;
                                let mut b = l.borrow_mut();
                                if k >= b.len() {
                                    return Err(Error::new(format!("this list has {} items, so there is no item numb({})", b.len(), k), target.span)
                                        .with_hint("counting starts at numb(0); use call list.push(...) to add items"));
                                }
                                b[k] = v;
                            }
                            Value::Map(m) => {
                                let k = ix.as_text("a map key", target.span)?;
                                m.borrow_mut().insert(k, v);
                            }
                            other => return Err(Error::new(format!("I cannot put a value inside {}", other.type_name()), target.span)),
                        }
                    }
                    _ => return Err(Error::new("set needs a variable or an item", target.span)),
                }
            }
            StmtKind::Show(e) => {
                let v = self.eval(e, env)?;
                writeln!(self.out, "{}", v.display())
                    .map_err(|_| Error::new("I could not write to the screen", span))?;
            }
            StmtKind::ExprStmt(e) => { self.eval(e, env)?; }
            StmtKind::If { branches, else_body } => {
                for (cond, body) in branches {
                    if self.eval(cond, env)?.as_bool("if so", cond.span)? { return self.block(body, env); }
                }
                if let Some(b) = else_body { return self.block(b, env); }
            }
            StmtKind::Repeat { count, body } => {
                let n = self.eval(count, env)?.as_num("repeat", count.span)?;
                if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
                    return Err(Error::new("repeat needs a whole numb of times, like numb(5)", count.span));
                }
                for _ in 0..(n as u64) {
                    match self.block(body, env)? {
                        Flow::Stop => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                }
            }
            StmtKind::RepeatWith { var, from, to, step, body } => {
                let mut i = self.eval(from, env)?.as_num("repeat with", span)?;
                let end = self.eval(to, env)?.as_num("repeat with", span)?;
                let st = match step { Some(e) => self.eval(e, env)?.as_num("step", e.span)?, None => 1.0 };
                if st == 0.0 || !st.is_finite() {
                    return Err(Error::new("step cannot be numb(0)", span).with_hint("use a positive or negative step"));
                }
                while (st > 0.0 && i <= end) || (st < 0.0 && i >= end) {
                    env.borrow_mut().assign(var, Value::Num(i));
                    match self.block(body, env)? {
                        Flow::Stop => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                    i += st;
                }
                env.borrow_mut().assign(var, Value::Num(i));
            }
            StmtKind::Conloop { cond, body } => {
                loop {
                    if !self.eval(cond, env)?.as_bool("conloop", cond.span)? { break; }
                    match self.block(body, env)? {
                        Flow::Stop => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                }
            }
            StmtKind::Make { name, params, body } => {
                let f = Value::Func(Rc::new(Func {
                    name: name.clone(), params: params.clone(), body: body.clone(), env: env.clone(),
                }));
                env.borrow_mut().define(name, f);
                crate::task::register_function(name, params, body);
            }
            StmtKind::GiveBack(e) => {
                return Ok(Flow::Return(match e { Some(e) => self.eval(e, env)?, None => Value::Nothing }));
            }
            StmtKind::Stop => return Ok(Flow::Stop),
            StmtKind::Skip => return Ok(Flow::Skip),
            StmtKind::Use { module, path, runtime } => {
                let v = match (runtime.as_deref(), path.as_deref()) {
                    (Some("rust"), Some(pkg)) => native::module(pkg).ok_or_else(|| {
                        Error::new(format!("no native module `{}` in this build", pkg), span)
                            .with_hint(format!("rebuild with: cargo build --release --features {}", pkg))
                    })?,
                    (Some(rt), Some(pkg)) => Value::Bridge(Rc::new(BridgeRef {
                        runtime: rt.to_string(), package: pkg.to_string(),
                    })),
                    (None, Some(p)) => self.load_script(p, span)?,
                    _ => self.modules.get(module).cloned().ok_or_else(|| {
                        Error::new(format!("I do not know a library named `{}`", module), span)
                            .with_hint(format!("available libraries: {}", stdlib::module_names().join(", ")))
                    })?,
                };
                env.borrow_mut().define(module, v);
            }
            StmtKind::Try { body, err_var, handler } => match self.block(body, env) {
                Ok(f) => return Ok(f),
                Err(e) => {
                    env.borrow_mut().assign(err_var, Value::text(e.message.clone()));
                    return self.block(handler, env);
                }
            },
            StmtKind::Fail(e) => {
                let v = self.eval(e, env)?;
                return Err(Error::new(v.display(), span).with_hint("this error came from a `fail` in your program"));
            }
        }
        Ok(Flow::Next)
    }

    fn want_index(&self, v: &Value, span: Span) -> Result<usize, Error> {
        let n = v.as_num("an item position", span)?;
        if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
            return Err(Error::new("an item position must be a whole numb like numb(0)", span)
                .with_hint("counting starts at numb(0)"));
        }
        Ok(n as usize)
    }

    fn load_script(&mut self, rel: &str, span: Span) -> Result<Value, Error> {
        let path = self.base_dir.join(rel);
        let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
        if let Some(v) = self.loaded.get(&canon) { return Ok(v.clone()); }
        let src = std::fs::read_to_string(&path).map_err(|e| {
            Error::new(format!("I could not open `{}`: {}", rel, e), span)
                .with_hint("the path is relative to the file that uses it")
        })?;
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "script".into());
        let display = path.display().to_string();
        let prog = parser::parse(&src).map_err(|e| e.in_file(display.clone(), src.clone()))?;
        check::check(&prog).map_err(|e| e.in_file(display.clone(), src.clone()))?;
        if self.depth > 64 { return Err(Error::new("too many scripts inside scripts", span)); }

        let env = Env::new(Some(self.globals.clone()));
        let placeholder = Value::Module(Rc::new(Module { name: name.clone(), items: BTreeMap::new() }));
        self.loaded.insert(canon.clone(), placeholder);
        let saved = self.base_dir.clone();
        self.base_dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
        self.depth += 1;
        let res = self.block(&prog, &env);
        self.depth -= 1;
        self.base_dir = saved;
        res.map_err(|e| e.in_file(display.clone(), src.clone()))?;

        let items = env.borrow().vars.clone();
        let module = Value::Module(Rc::new(Module { name: name.clone(), items }));
        self.loaded.insert(canon, module.clone());
        self.modules.insert(name, module.clone());
        Ok(module)
    }

        /// Call a function by name with already-evaluated arguments.
    pub fn call_named(&mut self, name: &str, args: Vec<Value>) -> Result<Value, Error> {
        let g = self.globals.clone();
        let callee = g.borrow().get(name).ok_or_else(|| {
            Error::new(format!("I do not know a function named `{}`", name), Span::new(0, 0))
        })?;
        self.call(callee, args, Span::new(0, 0))
    }

    pub fn eval(&mut self, e: &Expr, env: &EnvRef) -> Result<Value, Error> {
        let span = e.span;
        match &e.kind {
            ExprKind::Num(n) => Ok(Value::Num(*n)),
            ExprKind::Text(t) => Ok(Value::text(t)),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Nothing => Ok(Value::Nothing),
            ExprKind::Var(name) => env.borrow().get(name).ok_or_else(|| {
                Error::new(format!("I do not know `{}`", name), span)
                    .with_hint(format!("create it first: let({}) numb(0)", name))
            }),
            ExprKind::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for i in items { out.push(self.eval(i, env)?); }
                Ok(Value::list(out))
            }
            ExprKind::Map(pairs) => {
                let mut m = BTreeMap::new();
                for (k, v) in pairs {
                    let key = self.eval(k, env)?.as_text("a map key", k.span)?;
                    let val = self.eval(v, env)?;
                    m.insert(key, val);
                }
                Ok(Value::map(m))
            }
            ExprKind::Unary { op, expr } => {
                let v = self.eval(expr, env)?;
                match op {
                    UnOp::Neg => Ok(Value::Num(-v.as_num("minus in front of a value", span)?)),
                    UnOp::Not => Ok(Value::Bool(!v.as_bool("not", span)?)),
                }
            }
            ExprKind::Binary { op, left, right } => {
                if matches!(op, BinOp::And | BinOp::Or) {
                    let l = self.eval(left, env)?.as_bool(op_name(*op), span)?;
                    if *op == BinOp::And && !l { return Ok(Value::Bool(false)); }
                    if *op == BinOp::Or && l { return Ok(Value::Bool(true)); }
                    return Ok(Value::Bool(self.eval(right, env)?.as_bool(op_name(*op), span)?));
                }
                let l = self.eval(left, env)?;
                let r = self.eval(right, env)?;
                self.binary(*op, l, r, span)
            }
            ExprKind::Index { target, index } => {
                let t = self.eval(target, env)?;
                let i = self.eval(index, env)?;
                self.index(&t, &i, span)
            }
            ExprKind::Ask(prompt) => {
                let p = self.eval(prompt, env)?;
                write!(self.out, "{}", p.display())
                    .map_err(|_| Error::new("I could not write to the screen", span))?;
                self.out.flush().ok();
                let mut line = String::new();
                self.input.read_line(&mut line)
                    .map_err(|e| Error::new(format!("I could not read the answer: {}", e), span))?;
                while line.ends_with('\n') || line.ends_with('\r') { line.pop(); }
                Ok(Value::text(line))
            }
            ExprKind::Call { path, args } => {
                // Python / Node bridge call: call np.linalg.solve(...)
                if path.len() >= 2 {
                    let found = env.borrow().get(&path[0]);
                    if let Some(Value::Bridge(b)) = found {
                        let mut vals = Vec::with_capacity(args.len());
                        for a in args { vals.push(self.eval(a, env)?); }
                        let rt = bridge::Runtime::from_name(&b.runtime)
                            .ok_or_else(|| Error::new("unknown bridge", span))?;
                        return self.bridges.call(rt, &b.package, &path[1..].join("."), &vals, span);
                    }
                }
                let callee = self.resolve(path, env, span)?;
                let mut vals = Vec::with_capacity(args.len());
                for a in args { vals.push(self.eval(a, env)?); }
                self.call(callee, vals, span)
            }
        }
    }

    fn resolve(&mut self, path: &[String], env: &EnvRef, span: Span) -> Result<Value, Error> {
        if path.len() == 1 {
            if let Some(v) = env.borrow().get(&path[0]) { return Ok(v); }
            let hint = if self.modules.contains_key(&path[0]) {
                format!("`{}` is a library - write call {}.function(...)", path[0], path[0])
            } else { format!("define it with: make {} ... end make", path[0]) };
            return Err(Error::new(format!("I do not know a function named `{}`", path[0]), span).with_hint(hint));
        }
        if path.len() == 2 {
            let base = env.borrow().get(&path[0]).or_else(|| self.modules.get(&path[0]).cloned());
            return match base {
                Some(Value::Module(m)) => m.items.get(&path[1]).cloned().ok_or_else(|| {
                    Error::new(format!("`{}` has no function named `{}`", m.name, path[1]), span)
                        .with_hint(format!("{} has: {}", m.name, m.items.keys().cloned().collect::<Vec<_>>().join(", ")))
                }),
                Some(_) => Err(Error::new(format!("`{}` is not a library", path[0]), span)),
                None => Err(Error::new(format!("I do not know `{}`", path[0]), span)
                    .with_hint(format!("add `use {}` at the top of your file", path[0]))),
            };
        }
        Err(Error::new("a call can only be call name(...) or call library.name(...)", span)
            .with_hint("deep paths only work on python/js libraries, like call np.linalg.solve(...)"))
    }

    fn call(&mut self, callee: Value, args: Vec<Value>, span: Span) -> Result<Value, Error> {
        match callee {
            Value::Native(n) => {
                n.arity.check(args.len(), &n.name, span)?;
                let f = n.f.clone();
                f(&args, span)
            }
            Value::Func(func) => {
                if func.params.len() != args.len() {
                    return Err(Error::new(format!("{} needs {} value{}, but you gave {}",
                        func.name, func.params.len(), if func.params.len() == 1 { "" } else { "s" }, args.len()), span)
                        .with_hint(format!("it is defined as: make {} with {}", func.name,
                            func.params.iter().map(|p| format!("let({})", p)).collect::<Vec<_>>().join(", "))));
                }
                if self.depth >= 400 {
                    return Err(Error::new("too many calls inside calls - a function may be calling itself forever", span)
                        .with_hint("make sure a recursive function has a stopping condition"));
                }
                let env = Env::new(Some(func.env.clone()));
                for (p, a) in func.params.iter().zip(args.into_iter()) { env.borrow_mut().define(p, a); }
                self.depth += 1;
                self.stack.push(format!("{}()", func.name));
                let res = self.block(&func.body, &env);
                self.stack.pop();
                self.depth -= 1;
                match res {
                    Ok(Flow::Return(v)) => Ok(v),
                    Ok(_) => Ok(Value::Nothing),
                    Err(mut e) => { e.trace.push(format!("inside {}()", func.name)); Err(e) }
                }
            }
            other => Err(Error::new(format!("{} is not something I can call", other.type_name()), span)
                .with_hint("only functions made with `make` or library functions can be called")),
        }
    }

    fn index(&self, target: &Value, ix: &Value, span: Span) -> Result<Value, Error> {
        match target {
            Value::List(l) => {
                let i = self.want_index(ix, span)?;
                let b = l.borrow();
                b.get(i).cloned().ok_or_else(|| {
                    Error::new(format!("this list has {} items, so there is no item numb({})", b.len(), i), span)
                        .with_hint("counting starts at numb(0)")
                })
            }
            Value::Map(m) => {
                let k = ix.as_text("a map key", span)?;
                let b = m.borrow();
                b.get(&k).cloned().ok_or_else(|| {
                    Error::new(format!("this map has no key \"{}\"", k), span)
                        .with_hint("check first with call map.has(let(m), text(key))")
                })
            }
            Value::Text(t) => {
                let i = self.want_index(ix, span)?;
                t.chars().nth(i).map(|c| Value::text(c.to_string())).ok_or_else(|| {
                    Error::new(format!("this text has {} letters, so there is no letter numb({})", t.chars().count(), i), span)
                })
            }
            other => Err(Error::new(format!("I cannot take an item out of {}", other.type_name()), span)
                .with_hint("`at` works on list, map and text")),
        }
    }

    fn binary(&self, op: BinOp, l: Value, r: Value, span: Span) -> Result<Value, Error> {
        let name = op_name(op);
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                let a = l.as_num(name, span)?;
                let b = r.as_num(name, span)?;
                if matches!(op, BinOp::Div | BinOp::Rem) && b == 0.0 {
                    return Err(Error::new(format!("you cannot use {} with numb(0)", name), span)
                        .with_hint("check the second value before dividing"));
                }
                Ok(Value::Num(match op {
                    BinOp::Add => a + b, BinOp::Sub => a - b, BinOp::Mul => a * b,
                    BinOp::Div => a / b, _ => a % b,
                }))
            }
            BinOp::Concat => {
                let a = l.as_text(name, span)?;
                let b = r.as_text(name, span)?;
                Ok(Value::text(format!("{}{}", a, b)))
            }
            BinOp::Eq => Ok(Value::Bool(equals(&l, &r))),
            BinOp::Ne => Ok(Value::Bool(!equals(&l, &r))),
            BinOp::Gt | BinOp::Lt | BinOp::Ge | BinOp::Le => {
                let ord = match (&l, &r) {
                    (Value::Num(a), Value::Num(b)) => a.partial_cmp(b)
                        .ok_or_else(|| Error::new("these numbers cannot be compared", span))?,
                    (Value::Text(a), Value::Text(b)) => a.cmp(b),
                    _ => return Err(Error::new(format!("{} can only compare two numbs or two texts, but got {} and {}",
                        name, l.type_name(), r.type_name()), span)
                        .with_hint("convert values so both sides are the same kind")),
                };
                use std::cmp::Ordering::*;
                Ok(Value::Bool(match op {
                    BinOp::Gt => ord == Greater,
                    BinOp::Lt => ord == Less,
                    BinOp::Ge => ord != Less,
                    _ => ord != Greater,
                }))
            }
            BinOp::And | BinOp::Or => unreachable!(),
        }
    }
}