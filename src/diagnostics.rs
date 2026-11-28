//! Plain-English error reporting with source snippets.
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span { pub start: usize, pub end: usize }

impl Span {
    pub fn new(start: usize, end: usize) -> Self { Span { start, end } }
    pub fn merge(a: Span, b: Span) -> Span {
        Span { start: a.start.min(b.start), end: a.end.max(b.end) }
    }
}

#[derive(Clone, Debug)]
pub struct Error {
    pub message: String,
    pub span: Span,
    pub hint: Option<String>,
    pub trace: Vec<String>,
    pub file: Option<String>,
    pub source: Option<String>,
}

impl Error {
    pub fn new(message: impl Into<String>, span: Span) -> Self {
        Error { message: message.into(), span, hint: None, trace: Vec::new(), file: None, source: None }
    }
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self { self.hint = Some(hint.into()); self }
    pub fn in_file(mut self, file: impl Into<String>, source: impl Into<String>) -> Self {
        self.file = Some(file.into()); self.source = Some(source.into()); self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}", self.message) }
}
impl std::error::Error for Error {}

pub fn render(err: &Error, file: &str, src: &str) -> String {
    let file = err.file.as_deref().unwrap_or(file);
    let src = err.source.as_deref().unwrap_or(src);
    let start = err.span.start.min(src.len());
    let mut line_no = 1usize;
    let mut line_start = 0usize;
    for (i, c) in src.char_indices() {
        if i >= start { break; }
        if c == '\n' { line_no += 1; line_start = i + 1; }
    }
    let line_start = line_start.min(start);
    let line_end = src[line_start..].find('\n').map(|p| line_start + p).unwrap_or(src.len());
    let line_text = &src[line_start..line_end];
    let col = src[line_start..start].chars().count() + 1;
    let caret = err.span.end.saturating_sub(start).max(1)
        .min(line_end.saturating_sub(start).max(1));

    let g = line_no.to_string().len().max(3);
    let pad = " ".repeat(g);
    let mut o = String::new();
    o.push_str(&format!("hydrav error: {}\n", err.message));
    o.push_str(&format!("{}--> {}:{}:{}\n", " ".repeat(g - 1), file, line_no, col));
    o.push_str(&format!("{} |\n", pad));
    o.push_str(&format!("{} | {}\n", line_no, line_text));
    o.push_str(&format!("{} | {}{}\n", pad, " ".repeat(col - 1), "^".repeat(caret)));
    if let Some(h) = &err.hint {
        o.push_str(&format!("{} |\n", pad));
        o.push_str(&format!("{} = help: {}\n", pad, h));
    }
    for f in &err.trace { o.push_str(&format!("{} = while running: {}\n", pad, f)); }
    o
}