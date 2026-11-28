//! Static checks before your program runs.
use std::collections::{BTreeMap, HashSet};

use crate::ast::*;
use crate::diagnostics::{Error, Span};
use crate::stdlib;
use crate::value::Value;

pub fn check(program: &[Stmt]) -> Result<(), Error> {
    let mut all = HashSet::new();
    let mut arities = BTreeMap::new();
    collect(program, &mut all, &mut arities);
    let mut c = Checker {
        scopes: vec![HashSet::new()], fn_depth: 0, loop_depth: 0,
        all, arities, modules: stdlib::builtin_modules(),
    };
    for s in program { c.stmt(s)?; }
    Ok(())
}

fn collect(stmts: &[Stmt], all: &mut HashSet<String>, ar: &mut BTreeMap<String, usize>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Let { name, .. } => { all.insert(name.clone()); }
            StmtKind::Make { name, params, body } => {
                all.insert(name.clone());
                ar.insert(name.clone(), params.len());
                for p in params { all.insert(p.clone()); }
                collect(body, all, ar);
            }
            StmtKind::If { branches, else_body } => {
                for (_, b) in branches { collect(b, all, ar); }
                if let Some(b) = else_body { collect(b, all, ar); }
            }
            StmtKind::Repeat { body, .. } | StmtKind::Conloop { body, .. } => collect(body, all, ar),
            StmtKind::RepeatWith { var, body, .. } => { all.insert(var.clone()); collect(body, all, ar); }
            StmtKind::Try { body, err_var, handler } => {
                all.insert(err_var.clone()); collect(body, all, ar); collect(handler, all, ar);
            }
            StmtKind::Use { module, .. } => { all.insert(module.clone()); }
            _ => {}
        }
    }
}

struct Checker {
    scopes: Vec<HashSet<String>>,
    fn_depth: usize,
    loop_depth: usize,
    all: HashSet<String>,
    arities: BTreeMap<String, usize>,
    modules: BTreeMap<String, Value>,
}

impl Checker {
    fn declare(&mut self, n: &str) { self.scopes.last_mut().unwrap().insert(n.to_string()); }
    fn known(&self, n: &str) -> bool {
        self.scopes.iter().any(|s| s.contains(n)) || (self.fn_depth > 0 && self.all.contains(n))
    }
    fn block(&mut self, stmts: &[Stmt]) -> Result<(), Error> {
        for s in stmts { self.stmt(s)?; }
        Ok(())
    }
    fn stmt(&mut self, s: &Stmt) -> Result<(), Error> {
        let span = s.span;
        match &s.kind {
            StmtKind::Let { name, value } => { self.expr(value)?; self.declare(name); }
            StmtKind::Set { target, value } => { self.expr(target)?; self.expr(value)?; }
            StmtKind::Show(e) | StmtKind::ExprStmt(e) | StmtKind::Fail(e) => self.expr(e)?,
            StmtKind::If { branches, else_body } => {
                for (c, b) in branches { self.expr(c)?; self.block(b)?; }
                if let Some(b) = else_body { self.block(b)?; }
            }
            StmtKind::Repeat { count, body } => {
                self.expr(count)?; self.loop_depth += 1; self.block(body)?; self.loop_depth -= 1;
            }
            StmtKind::RepeatWith { var, from, to, step, body } => {
                self.expr(from)?; self.expr(to)?;
                if let Some(e) = step { self.expr(e)?; }
                self.declare(var); self.loop_depth += 1; self.block(body)?; self.loop_depth -= 1;
            }
            StmtKind::Conloop { cond, body } => {
                self.expr(cond)?; self.loop_depth += 1; self.block(body)?; self.loop_depth -= 1;
            }
            StmtKind::Make { name, params, body } => {
                self.declare(name);
                let mut seen = HashSet::new();
                for p in params {
                    if !seen.insert(p.clone()) {
                        return Err(Error::new(format!("{} is used twice as a parameter of {}", p, name), span));
                    }
                }
                let mut scope = HashSet::new();
                for p in params { scope.insert(p.clone()); }
                self.scopes.push(scope);
                self.fn_depth += 1;
                self.block(body)?;
                self.fn_depth -= 1;
                self.scopes.pop();
            }
            StmtKind::GiveBack(e) => {
                if self.fn_depth == 0 {
                    return Err(Error::new("give back only works inside a make block", span)
                        .with_hint("put it inside make name ... end make"));
                }
                if let Some(e) = e { self.expr(e)?; }
            }
            StmtKind::Stop | StmtKind::Skip => {
                if self.loop_depth == 0 {
                    return Err(Error::new("stop and skip only work inside repeat or conloop", span));
                }
            }
            StmtKind::Use { module, path, runtime } => {
                if runtime.is_none() && path.is_none() && !self.modules.contains_key(module) {
                    return Err(Error::new(format!("I do not know a library named `{}`", module), span)
                        .with_hint(format!("available libraries: {}", stdlib::module_names().join(", "))));
                }
                self.declare(module);
            }
            StmtKind::Try { body, err_var, handler } => {
                self.block(body)?; self.declare(err_var); self.block(handler)?;
            }
        }
        Ok(())
    }
    fn expr(&mut self, e: &Expr) -> Result<(), Error> {
        let span = e.span;
        match &e.kind {
            ExprKind::Var(n) => {
                if !self.known(n) {
                    let hint = if self.modules.contains_key(n) {
                        format!("add `use {}` at the top of your file", n)
                    } else { format!("create it first: let({}) numb(0)", n) };
                    return Err(Error::new(format!("I do not know `{}`", n), span).with_hint(hint));
                }
            }
            ExprKind::List(items) => { for i in items { self.expr(i)?; } }
            ExprKind::Map(pairs) => { for (k, v) in pairs { self.expr(k)?; self.expr(v)?; } }
            ExprKind::Unary { expr, .. } | ExprKind::Ask(expr) => self.expr(expr)?,
            ExprKind::Binary { left, right, .. } => { self.expr(left)?; self.expr(right)?; }
            ExprKind::Index { target, index } => { self.expr(target)?; self.expr(index)?; }
            ExprKind::Call { path, args } => {
                for a in args { self.expr(a)?; }
                self.call(path, args.len(), span)?;
            }
            _ => {}
        }
        Ok(())
    }
    fn call(&mut self, path: &[String], n: usize, span: Span) -> Result<(), Error> {
        if path.is_empty() { return Err(Error::new("a call needs a name", span)); }
        if path.len() == 1 {
            if !self.known(&path[0]) {
                return Err(Error::new(format!("I do not know a function named `{}`", path[0]), span)
                    .with_hint(format!("define it with: make {} ... end make", path[0])));
            }
            if let Some(want) = self.arities.get(&path[0]) {
                if *want != n {
                    return Err(Error::new(format!("{} needs {} value{}, but you gave {}",
                        path[0], want, if *want == 1 { "" } else { "s" }, n), span));
                }
            }
            return Ok(());
        }
        // Imported scripts, bridges and native modules: checked at run time.
        if self.scopes.iter().any(|s| s.contains(&path[0])) && !self.modules.contains_key(&path[0]) {
            return Ok(());
        }
        if path.len() != 2 {
            return Err(Error::new("a call can only be call name(...) or call library.name(...)", span));
        }
        let m = match self.modules.get(&path[0]) {
            Some(Value::Module(m)) => m.clone(),
            _ => return Err(Error::new(format!("I do not know a library named `{}`", path[0]), span)
                .with_hint(format!("available libraries: {}", stdlib::module_names().join(", ")))),
        };
        if !self.known(&path[0]) {
            return Err(Error::new(format!("you must write `use {}` before calling it", path[0]), span)
                .with_hint(format!("put `use {}` at the top of your file", path[0])));
        }
        match m.items.get(&path[1]) {
            Some(Value::Native(f)) => f.arity.check(n, &f.name, span),
            Some(_) => Ok(()),
            None => Err(Error::new(format!("`{}` has no function named `{}`", path[0], path[1]), span)
                .with_hint(format!("{} has: {}", path[0], m.items.keys().cloned().collect::<Vec<_>>().join(", ")))),
        }
    }
}