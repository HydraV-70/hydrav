//! The shape of a Hydrav program.
use crate::diagnostics::Span;

#[derive(Clone, Debug)]
pub struct Expr { pub kind: ExprKind, pub span: Span }

#[derive(Clone, Debug)]
pub enum ExprKind {
    Num(f64), Text(String), Bool(bool), Nothing, Var(String),
    List(Vec<Expr>), Map(Vec<(Expr, Expr)>),
    Unary { op: UnOp, expr: Box<Expr> },
    Binary { op: BinOp, left: Box<Expr>, right: Box<Expr> },
    Index { target: Box<Expr>, index: Box<Expr> },
    Call { path: Vec<String>, args: Vec<Expr> },
    Ask(Box<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnOp { Neg, Not }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinOp { Add, Sub, Mul, Div, Rem, Concat, Eq, Ne, Gt, Lt, Ge, Le, And, Or }

#[derive(Clone, Debug)]
pub struct Stmt { pub kind: StmtKind, pub span: Span }

#[derive(Clone, Debug)]
pub enum StmtKind {
    Let { name: String, value: Expr },
    Set { target: Expr, value: Expr },
    Show(Expr),
    ExprStmt(Expr),
    If { branches: Vec<(Expr, Vec<Stmt>)>, else_body: Option<Vec<Stmt>> },
    Repeat { count: Expr, body: Vec<Stmt> },
    RepeatWith { var: String, from: Expr, to: Expr, step: Option<Expr>, body: Vec<Stmt> },
    Conloop { cond: Expr, body: Vec<Stmt> },
    Make { name: String, params: Vec<String>, body: Vec<Stmt> },
    GiveBack(Option<Expr>),
    Stop,
    Skip,
    /// runtime: None = builtin or script, Some("python"|"js") = bridge, Some("rust") = native
    Use { module: String, path: Option<String>, runtime: Option<String> },
    Try { body: Vec<Stmt>, err_var: String, handler: Vec<Stmt> },
    Fail(Expr),
}