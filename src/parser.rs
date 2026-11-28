//! Recursive-descent parser + Pratt precedence for expressions.
use crate::ast::*;
use crate::diagnostics::{Error, Span};
use crate::lexer::{lex, Tok, Token};

pub struct Parser { toks: Vec<Token>, pos: usize }

pub fn parse(src: &str) -> Result<Vec<Stmt>, Error> {
    let toks = lex(src)?;
    let mut p = Parser { toks, pos: 0 };
    p.program()
}

impl Parser {
    fn last(&self) -> usize { self.toks.len() - 1 }
    fn peek(&self) -> &Tok { &self.toks[self.pos.min(self.last())].tok }
    fn span(&self) -> Span { self.toks[self.pos.min(self.last())].span }
    fn prev_span(&self) -> Span { self.toks[self.pos.saturating_sub(1).min(self.last())].span }
    fn bump(&mut self) -> Token {
        let t = self.toks[self.pos.min(self.last())].clone();
        if self.pos < self.last() { self.pos += 1; }
        t
    }
    fn eat(&mut self, t: &Tok) -> bool { if self.peek() == t { self.bump(); true } else { false } }
    fn expect(&mut self, t: &Tok, msg: &str, hint: &str) -> Result<Token, Error> {
        if self.peek() == t { Ok(self.bump()) } else { Err(Error::new(msg, self.span()).with_hint(hint)) }
    }
    fn skip_nl(&mut self) { while matches!(self.peek(), Tok::Newline) { self.bump(); } }
    fn err(&self, msg: &str, hint: &str) -> Error { Error::new(msg, self.span()).with_hint(hint) }
    fn starts_expr(&self) -> bool {
        matches!(self.peek(), Tok::Num(_) | Tok::Text(_) | Tok::True | Tok::False | Tok::Nothing
            | Tok::LetVar(_) | Tok::ListStart | Tok::MapStart | Tok::Ask | Tok::Call
            | Tok::LParen | Tok::Minus | Tok::Not)
    }
    fn after_stmt_ok(&self) -> bool {
        matches!(self.peek(), Tok::Newline | Tok::Eof | Tok::EndIf | Tok::EndRepeat | Tok::EndConloop
            | Tok::EndMake | Tok::EndTry | Tok::IfNot | Tok::IfNotSo | Tok::Catch)
    }
    fn letvar(&mut self, what: &str) -> Result<String, Error> {
        match self.peek().clone() {
            Tok::LetVar(n) => { self.bump(); Ok(n) }
            _ => Err(self.err(&format!("{} must be written as let(name)", what), "example: let(x)")),
        }
    }
    fn name(&mut self, what: &str) -> Result<String, Error> {
        match self.peek().clone() {
            Tok::Ident(n) => { self.bump(); Ok(n) }
            _ => Err(self.err(&format!("I need a name for {}", what), "use letters, digits and _ , starting with a letter")),
        }
    }

    fn program(&mut self) -> Result<Vec<Stmt>, Error> {
        let mut out = Vec::new();
        self.skip_nl();
        while !matches!(self.peek(), Tok::Eof) {
            out.push(self.statement()?);
            if !self.after_stmt_ok() {
                return Err(self.err("I expected a new line after this statement", "put each statement on its own line"));
            }
            self.skip_nl();
        }
        Ok(out)
    }

    fn block(&mut self, stops: &[Tok]) -> Result<Vec<Stmt>, Error> {
        let mut out = Vec::new();
        loop {
            self.skip_nl();
            if matches!(self.peek(), Tok::Eof) || stops.contains(self.peek()) { break; }
            out.push(self.statement()?);
            if !self.after_stmt_ok() {
                return Err(self.err("I expected a new line after this statement", "put each statement on its own line"));
            }
        }
        Ok(out)
    }

    fn statement(&mut self) -> Result<Stmt, Error> {
        let start = self.span();
        let t = self.peek().clone();
        let kind = match t {
            Tok::LetVar(name) => {
                self.bump();
                self.eat(&Tok::Assign);
                if self.starts_expr() { StmtKind::Let { name, value: self.expr(0)? } }
                else { StmtKind::ExprStmt(Expr { kind: ExprKind::Var(name), span: start }) }
            }
            Tok::Show => { self.bump(); StmtKind::Show(self.expr(0)?) }
            Tok::Set => {
                self.bump();
                let target = self.expr(0)?;
                if !matches!(target.kind, ExprKind::Var(_) | ExprKind::Index { .. }) {
                    return Err(Error::new("set can only change a variable or an item of a list/map", target.span)
                        .with_hint("example: set let(xs) at numb(0) to numb(9)"));
                }
                self.expect(&Tok::To, "set needs `to` before the new value", "set let(x) to numb(5)")?;
                StmtKind::Set { target, value: self.expr(0)? }
            }
            Tok::IfSo => {
                self.bump();
                let cond = self.expr(0)?;
                let body = self.block(&[Tok::IfNotSo, Tok::IfNot, Tok::EndIf])?;
                let mut branches = vec![(cond, body)];
                let mut else_body = None;
                loop {
                    self.skip_nl();
                    match self.peek() {
                        Tok::IfNotSo => {
                            self.bump();
                            let c = self.expr(0)?;
                            let b = self.block(&[Tok::IfNotSo, Tok::IfNot, Tok::EndIf])?;
                            branches.push((c, b));
                        }
                        Tok::IfNot => { self.bump(); else_body = Some(self.block(&[Tok::EndIf])?); break; }
                        _ => break,
                    }
                }
                self.expect(&Tok::EndIf, "this if is missing `end if`", "close the block with: end if")?;
                StmtKind::If { branches, else_body }
            }
            Tok::Repeat => {
                self.bump();
                let count = self.expr(0)?;
                let body = self.block(&[Tok::EndRepeat])?;
                self.expect(&Tok::EndRepeat, "this repeat is missing `end repeat`", "close the block with: end repeat")?;
                StmtKind::Repeat { count, body }
            }
            Tok::RepeatWith => {
                self.bump();
                let var = self.letvar("the loop counter")?;
                self.expect(&Tok::From, "repeat with needs `from`", "repeat with let(i) from numb(1) to numb(10)")?;
                let from = self.expr(0)?;
                self.expect(&Tok::To, "repeat with needs `to`", "repeat with let(i) from numb(1) to numb(10)")?;
                let to = self.expr(0)?;
                let step = if self.eat(&Tok::Step) { Some(self.expr(0)?) } else { None };
                let body = self.block(&[Tok::EndRepeat])?;
                self.expect(&Tok::EndRepeat, "this repeat is missing `end repeat`", "close the block with: end repeat")?;
                StmtKind::RepeatWith { var, from, to, step, body }
            }
            Tok::Conloop => {
                self.bump();
                let cond = self.expr(0)?;
                let body = self.block(&[Tok::EndConloop])?;
                self.expect(&Tok::EndConloop, "this conloop is missing `end conloop`", "close the block with: end conloop")?;
                StmtKind::Conloop { cond, body }
            }
            Tok::Make => {
                self.bump();
                let name = self.name("the function")?;
                let mut params = Vec::new();
                if self.eat(&Tok::With) {
                    loop { params.push(self.letvar("a parameter")?); if !self.eat(&Tok::Comma) { break; } }
                }
                let body = self.block(&[Tok::EndMake])?;
                self.expect(&Tok::EndMake, "this make is missing `end make`", "close the function with: end make")?;
                StmtKind::Make { name, params, body }
            }
            Tok::GiveBack => {
                self.bump();
                StmtKind::GiveBack(if self.starts_expr() { Some(self.expr(0)?) } else { None })
            }
            Tok::Stop => { self.bump(); StmtKind::Stop }
            Tok::Skip => { self.bump(); StmtKind::Skip }
            Tok::Use => {
                self.bump();
                match self.peek().clone() {
                    Tok::Script(path) => {
                        self.bump();
                        let stem = std::path::Path::new(&path).file_stem()
                            .map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| path.clone());
                        StmtKind::Use { module: stem, path: Some(path), runtime: None }
                    }
                    Tok::Ident(name) if matches!(name.as_str(), "python" | "js" | "node" | "rust") => {
                        self.bump();
                        self.expect(&Tok::LParen, "write the package inside ( )", "use python(numpy)")?;
                        let pkg = match self.peek().clone() {
                            Tok::Ident(n) => { self.bump(); n }
                            Tok::Text(t) => { self.bump(); t }
                            _ => return Err(self.err("I need a package name",
                                "use python(numpy)  or  use python(text(scikit-learn))")),
                        };
                        self.expect(&Tok::RParen, "close the package with )", "use python(numpy)")?;
                        let mut alias = pkg.clone();
                        if matches!(self.peek(), Tok::Ident(w) if w == "as") {
                            self.bump();
                            alias = self.name("the short name")?;
                        }
                        let rt = if name == "node" { "js".to_string() } else { name };
                        StmtKind::Use { module: alias, path: Some(pkg), runtime: Some(rt) }
                    }
                    Tok::Ident(name) => {
                        self.bump();
                        StmtKind::Use { module: name, path: None, runtime: None }
                    }
                    _ => return Err(self.err("use needs a library name",
                        "use math | use script(helpers.hv) | use python(numpy) | use js(lodash) | use rust(regex)")),
                }
            }
            Tok::Try => {
                self.bump();
                let body = self.block(&[Tok::Catch])?;
                self.expect(&Tok::Catch, "this try is missing `catch`", "write: catch let(err)")?;
                let err_var = self.letvar("the error variable")?;
                let handler = self.block(&[Tok::EndTry])?;
                self.expect(&Tok::EndTry, "this try is missing `end try`", "close the block with: end try")?;
                StmtKind::Try { body, err_var, handler }
            }
            Tok::Fail => { self.bump(); StmtKind::Fail(self.expr(0)?) }
            _ => {
                if self.starts_expr() { StmtKind::ExprStmt(self.expr(0)?) }
                else {
                    return Err(self.err("I do not know how to start a line like this",
                        "lines start with let(...), show, ask, if so, repeat, conloop, make, call, use, set, try"));
                }
            }
        };
        Ok(Stmt { kind, span: Span::merge(start, self.prev_span()) })
    }

    fn args(&mut self) -> Result<Vec<Expr>, Error> {
        let mut args = Vec::new();
        self.skip_nl();
        if self.eat(&Tok::RParen) { return Ok(args); }
        loop {
            self.skip_nl();
            args.push(self.expr(0)?);
            self.skip_nl();
            if self.eat(&Tok::Comma) { continue; }
            self.expect(&Tok::RParen, "I expected ) to close this list of values", "add a ) here")?;
            break;
        }
        Ok(args)
    }

    fn expr(&mut self, min_bp: u8) -> Result<Expr, Error> {
        let start = self.span();
        let t = self.peek().clone();
        let kind = match t {
            Tok::Num(v) => { self.bump(); ExprKind::Num(v) }
            Tok::BareNum(v) => return Err(Error::new(format!("write numb({}) instead of {}", v, v), self.span())
                .with_hint("every number in Hydrav is written as numb(...)")),
            Tok::Text(s) => { self.bump(); ExprKind::Text(s) }
            Tok::True => { self.bump(); ExprKind::Bool(true) }
            Tok::False => { self.bump(); ExprKind::Bool(false) }
            Tok::Nothing => { self.bump(); ExprKind::Nothing }
            Tok::LetVar(n) => { self.bump(); ExprKind::Var(n) }
            Tok::ListStart => { self.bump(); ExprKind::List(self.args()?) }
            Tok::MapStart => {
                self.bump();
                let mut pairs = Vec::new();
                self.skip_nl();
                if !self.eat(&Tok::RParen) {
                    loop {
                        self.skip_nl();
                        let k = self.expr(0)?;
                        self.expect(&Tok::To, "a map entry needs `to`", "example: map(text(name) to text(Ada))")?;
                        let v = self.expr(0)?;
                        pairs.push((k, v));
                        self.skip_nl();
                        if self.eat(&Tok::Comma) { continue; }
                        self.expect(&Tok::RParen, "I expected ) to close this map", "add a ) here")?;
                        break;
                    }
                }
                ExprKind::Map(pairs)
            }
            Tok::Ask => { self.bump(); ExprKind::Ask(Box::new(self.expr(20)?)) }
            Tok::Call => {
                self.bump();
                let mut path = vec![self.name("the function to call")?];
                while self.eat(&Tok::Dot) { path.push(self.name("the part after the dot")?); }
                self.expect(&Tok::LParen, "a call needs ( after the name", "example: call math.sqrt(numb(16))")?;
                ExprKind::Call { path, args: self.args()? }
            }
            Tok::LParen => {
                self.bump(); self.skip_nl();
                let inner = self.expr(0)?;
                self.skip_nl();
                self.expect(&Tok::RParen, "you opened ( but never closed it", "add a ) here")?;
                inner.kind
            }
            Tok::Minus => { self.bump(); ExprKind::Unary { op: UnOp::Neg, expr: Box::new(self.expr(12)?) } }
            Tok::Not => { self.bump(); ExprKind::Unary { op: UnOp::Not, expr: Box::new(self.expr(5)?) } }
            Tok::Ident(name) => {
                let hint = match name.as_str() {
                    "numb" => "numbers are written numb(10)",
                    "text" => "text is written text(hello)",
                    "list" => "lists are written list(numb(1), numb(2))",
                    "map" => "maps are written map(text(a) to numb(1))",
                    _ => "to read a variable write let(x); to run a function write call f(...)",
                };
                return Err(Error::new(format!("`{}` on its own is not a value", name), self.span()).with_hint(hint));
            }
            Tok::Newline => return Err(self.err("I expected a value here", "the line ended before the value was finished")),
            _ => return Err(self.err("I expected a value here",
                "values look like numb(10), text(hello), tru(y), let(x), list(...), call f(...)")),
        };
        let mut lhs = Expr { kind, span: Span::merge(start, self.prev_span()) };

        loop {
            let t = self.peek().clone();
            if matches!(t, Tok::At) {
                if 14 < min_bp { break; }
                self.bump();
                let index = self.expr(15)?;
                let span = Span::merge(lhs.span, index.span);
                lhs = Expr { kind: ExprKind::Index { target: Box::new(lhs), index: Box::new(index) }, span };
                continue;
            }
            let (op, bp) = match t {
                Tok::Or => (BinOp::Or, 2u8), Tok::And => (BinOp::And, 4),
                Tok::Eq => (BinOp::Eq, 6), Tok::Ne => (BinOp::Ne, 6), Tok::Gt => (BinOp::Gt, 6),
                Tok::Lt => (BinOp::Lt, 6), Tok::Ge => (BinOp::Ge, 6), Tok::Le => (BinOp::Le, 6),
                Tok::Plus => (BinOp::Add, 8), Tok::Minus => (BinOp::Sub, 8), Tok::Concat => (BinOp::Concat, 8),
                Tok::Multiply => (BinOp::Mul, 10), Tok::Divide => (BinOp::Div, 10), Tok::Remainder => (BinOp::Rem, 10),
                _ => break,
            };
            if bp < min_bp { break; }
            self.bump();
            let rhs = self.expr(bp + 1)?;
            let span = Span::merge(lhs.span, rhs.span);
            lhs = Expr { kind: ExprKind::Binary { op, left: Box::new(lhs), right: Box::new(rhs) }, span };
        }
        Ok(lhs)
    }
}