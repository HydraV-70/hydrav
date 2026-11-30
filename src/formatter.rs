//! `hydrav fmt` — canonical formatter.

use std::collections::BTreeMap;

use crate::ast::*;
use crate::diagnostics::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    English,
    Symbolic,
    Mixed,
}

impl Style {
    pub fn parse(s: &str) -> Option<Style> {
        match s {
            "english" | "en" => Some(Style::English),
            "symbolic" | "sym" => Some(Style::Symbolic),
            "mixed" | "keep" => Some(Style::Mixed),
            _ => None,
        }
    }
}

pub fn format(src: &str, style: Style) -> Result<String, Error> {
    // Collect line comments keyed by their byte offset.
    let mut comments: BTreeMap<usize, String> = BTreeMap::new();
    {
        let mut line = String::new();
        let mut line_start = 0usize;
        for (i, c) in src.char_indices() {
            if c == '\n' {
                let trimmed = line.trim();
                if trimmed.starts_with("//") {
                    comments.insert(line_start, trimmed.to_string());
                }
                line.clear();
                line_start = i + 1;
            } else {
                line.push(c);
            }
        }
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            comments.insert(line_start, trimmed.to_string());
        }
    }

    let program = crate::parser::parse(src)?;
    let mut f = Fmt { out: String::new(), indent: 0, style, comments, cursor: 0 };

    f.emit_between_comments(0, program.first().map(|s| s.span.start).unwrap_or(src.len()));
    for (i, s) in program.iter().enumerate() {
        let next_start = program.get(i + 1).map(|s| s.span.start).unwrap_or(src.len());
        f.emit_stmt(s);
        f.emit_between_comments(s.span.end, next_start);
    }
    f.emit_between_comments(f.cursor, src.len());
    Ok(normalise(f.out))
}

fn normalise(mut s: String) -> String {
    while s.contains("\n\n\n") { s = s.replace("\n\n\n", "\n\n"); }
    let s = s.trim_end().to_string();
    if s.is_empty() { return String::new(); }
    format!("{}\n", s)
}

struct Fmt {
    out: String,
    indent: usize,
    style: Style,
    comments: BTreeMap<usize, String>,
    cursor: usize,
}

impl Fmt {
    fn pad(&self) -> String { "    ".repeat(self.indent) }

    fn emit_between_comments(&mut self, from: usize, to: usize) {
        let mut positions: Vec<usize> = self.comments.range(from..to).map(|(p, _)| *p).collect();
        positions.sort();
        for p in positions {
            if let Some(c) = self.comments.get(&p).cloned() {
                self.out.push_str(&self.pad());
                self.out.push_str(&c);
                self.out.push('\n');
                self.cursor = p + c.len();
            }
        }
    }

    fn emit_stmt(&mut self, s: &Stmt) {
        let pad = self.pad();
        match &s.kind {
            StmtKind::Let { name, value } => {
                self.out.push_str(&pad);
                self.out.push_str(&format!("let({})", name));
                match &value.kind {
                    ExprKind::Var(n) if n == name => {} // bare read
                    _ => { self.out.push(' '); self.emit_expr(value); }
                }
                self.out.push('\n');
            }
            StmtKind::Set { target, value } => {
                self.out.push_str(&pad);
                self.out.push_str("set ");
                self.emit_expr(target);
                self.out.push_str(" to ");
                self.emit_expr(value);
                self.out.push('\n');
            }
            StmtKind::Show(e) => {
                self.out.push_str(&pad);
                self.out.push_str("show ");
                self.emit_expr(e);
                self.out.push('\n');
            }
            StmtKind::ExprStmt(e) => {
                self.out.push_str(&pad);
                self.emit_expr(e);
                self.out.push('\n');
            }
            StmtKind::If { branches, else_body } => {
                for (i, (cond, body)) in branches.iter().enumerate() {
                    self.out.push_str(&pad);
                    self.out.push_str(if i == 0 { "if so " } else { "if not so " });
                    self.emit_expr(cond);
                    self.out.push('\n');
                    self.indent += 1;
                    for s in body { self.emit_stmt(s); }
                    self.indent -= 1;
                }
                if let Some(body) = else_body {
                    self.out.push_str(&pad);
                    self.out.push_str("if not\n");
                    self.indent += 1;
                    for s in body { self.emit_stmt(s); }
                    self.indent -= 1;
                }
                self.out.push_str(&pad);
                self.out.push_str("end if\n");
            }
            StmtKind::Repeat { count, body } => {
                self.out.push_str(&pad);
                self.out.push_str("repeat ");
                self.emit_expr(count);
                self.out.push('\n');
                self.indent += 1;
                for s in body { self.emit_stmt(s); }
                self.indent -= 1;
                self.out.push_str(&pad);
                self.out.push_str("end repeat\n");
            }
            StmtKind::RepeatWith { var, from, to, step, body } => {
                self.out.push_str(&pad);
                self.out.push_str(&format!("repeat with let({}) from ", var));
                self.emit_expr(from);
                self.out.push_str(" to ");
                self.emit_expr(to);
                if let Some(s) = step {
                    self.out.push_str(" step ");
                    self.emit_expr(s);
                }
                self.out.push('\n');
                self.indent += 1;
                for s in body { self.emit_stmt(s); }
                self.indent -= 1;
                self.out.push_str(&pad);
                self.out.push_str("end repeat\n");
            }
            StmtKind::Conloop { cond, body } => {
                self.out.push_str(&pad);
                self.out.push_str("conloop ");
                self.emit_expr(cond);
                self.out.push('\n');
                self.indent += 1;
                for s in body { self.emit_stmt(s); }
                self.indent -= 1;
                self.out.push_str(&pad);
                self.out.push_str("end conloop\n");
            }
            StmtKind::Make { name, params, body } => {
                self.out.push_str(&pad);
                self.out.push_str(&format!("make {}", name));
                if !params.is_empty() {
                    self.out.push_str(" with ");
                    for (i, p) in params.iter().enumerate() {
                        if i > 0 { self.out.push_str(", "); }
                        self.out.push_str(&format!("let({})", p));
                    }
                }
                self.out.push('\n');
                self.indent += 1;
                for s in body { self.emit_stmt(s); }
                self.indent -= 1;
                self.out.push_str(&pad);
                self.out.push_str("end make\n");
            }
            StmtKind::GiveBack(None) => { self.out.push_str(&pad); self.out.push_str("give back\n"); }
            StmtKind::GiveBack(Some(e)) => {
                self.out.push_str(&pad);
                self.out.push_str("give back ");
                self.emit_expr(e);
                self.out.push('\n');
            }
            StmtKind::Stop => { self.out.push_str(&pad); self.out.push_str("stop\n"); }
            StmtKind::Skip => { self.out.push_str(&pad); self.out.push_str("skip\n"); }
            StmtKind::Use { module, path, runtime } => {
                self.out.push_str(&pad);
                self.out.push_str("use ");
                match (runtime.as_deref(), path.as_deref()) {
                    (Some(rt), Some(p)) => {
                        self.out.push_str(rt);
                        self.out.push('(');
                        if p.contains(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')) {
                            self.out.push_str("text(");
                            self.out.push_str(p);
                            self.out.push(')');
                        } else {
                            self.out.push_str(p);
                        }
                        self.out.push(')');
                        if module.as_str() != p {
                            self.out.push_str(" as ");
                            self.out.push_str(module);
                        }
                    }
                    (None, Some(p)) => {
                        self.out.push_str("script(");
                        self.out.push_str(p);
                        self.out.push(')');
                    }
                    _ => self.out.push_str(module),
                }
                self.out.push('\n');
            }
            StmtKind::Try { body, err_var, handler } => {
                self.out.push_str(&pad); self.out.push_str("try\n");
                self.indent += 1; for s in body { self.emit_stmt(s); } self.indent -= 1;
                self.out.push_str(&pad);
                self.out.push_str(&format!("catch let({})\n", err_var));
                self.indent += 1; for s in handler { self.emit_stmt(s); } self.indent -= 1;
                self.out.push_str(&pad); self.out.push_str("end try\n");
            }
            StmtKind::Fail(e) => {
                self.out.push_str(&pad);
                self.out.push_str("fail ");
                self.emit_expr(e);
                self.out.push('\n');
            }
        }
    }

    fn emit_expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Num(n) => self.out.push_str(&format!("numb({})", crate::value::fmt_num(*n))),
            ExprKind::Text(t) => self.out.push_str(&format!("text({})", t)),
            ExprKind::Bool(true) => self.out.push_str("tru(y)"),
            ExprKind::Bool(false) => self.out.push_str("fal(n)"),
            ExprKind::Nothing => self.out.push_str("nul()"),
            ExprKind::Var(n) => self.out.push_str(&format!("let({})", n)),
            ExprKind::List(items) => {
                self.out.push_str("list(");
                for (i, x) in items.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    self.emit_expr(x);
                }
                self.out.push(')');
            }
            ExprKind::Map(pairs) => {
                self.out.push_str("map(");
                for (i, (k, v)) in pairs.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    self.emit_expr(k);
                    self.out.push_str(" to ");
                    self.emit_expr(v);
                }
                self.out.push(')');
            }
            ExprKind::Unary { op, expr } => {
                self.out.push_str(match op { UnOp::Neg => "minus ", UnOp::Not => "not " });
                let need_paren = matches!(expr.kind, ExprKind::Binary { .. });
                if need_paren { self.out.push('('); }
                self.emit_expr(expr);
                if need_paren { self.out.push(')'); }
            }
            ExprKind::Binary { op, left, right } => {
                self.emit_expr(left);
                self.out.push(' ');
                self.out.push_str(self.binop_text(*op));
                self.out.push(' ');
                self.emit_expr(right);
            }
            ExprKind::Index { target, index } => {
                self.emit_expr(target);
                self.out.push_str(" at ");
                self.emit_expr(index);
            }
            ExprKind::Ask(prompt) => {
                self.out.push_str("ask ");
                self.emit_expr(prompt);
            }
            ExprKind::Call { path, args } => {
                self.out.push_str("call ");
                self.out.push_str(&path.join("."));
                self.out.push('(');
                for (i, a) in args.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    self.emit_expr(a);
                }
                self.out.push(')');
            }
        }
    }

    fn binop_text(&self, op: BinOp) -> &'static str {
        match self.style {
            Style::Symbolic => match op {
                BinOp::Add => "+", BinOp::Mul => "*", BinOp::Rem => "%",
                BinOp::Eq => "==", BinOp::Ne => "!=",
                BinOp::Gt => ">", BinOp::Lt => "<", BinOp::Ge => ">=", BinOp::Le => "<=",
                BinOp::And => "&&", BinOp::Or => "||",
                // No safe symbol for these (unary minus / comment ambiguity) - keep words.
                BinOp::Sub => "minus",
                BinOp::Div => "divided by",
                BinOp::Concat => "joined with",
            },
            Style::English | Style::Mixed => match op {
                BinOp::Add => "plus", BinOp::Sub => "minus", BinOp::Mul => "multiply",
                BinOp::Div => "divided by", BinOp::Rem => "remainder of",
                BinOp::Concat => "joined with",
                BinOp::Eq => "is equal to", BinOp::Ne => "is not equal to",
                BinOp::Gt => "is bigger than", BinOp::Lt => "is smaller than",
                BinOp::Ge => "is at least", BinOp::Le => "is at most",
                BinOp::And => "and also", BinOp::Or => "or else",
            },
        }
    }
}