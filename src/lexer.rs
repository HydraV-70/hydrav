//! Source text -> tokens. Multi-word English operators are recognised here.
use crate::diagnostics::{Error, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Num(f64), BareNum(f64), Text(String), Script(String),
    True, False, Nothing, LetVar(String), ListStart, MapStart, Ident(String),
    LParen, RParen, Comma, Dot, Assign,
    Show, Ask, Use, Call, Make, With, From, To, Step,
    Repeat, RepeatWith, Conloop,
    IfSo, IfNotSo, IfNot, EndIf, EndRepeat, EndConloop, EndMake, EndTry,
    GiveBack, Stop, Skip, Try, Catch, Fail, Set, At, Not,
    Plus, Minus, Multiply, Divide, Remainder, Concat,
    Eq, Ne, Gt, Lt, Ge, Le, And, Or, Newline, Eof,
}

#[derive(Clone, Debug)]
pub struct Token { pub tok: Tok, pub span: Span }

fn ident_start(c: u8) -> bool { c.is_ascii_alphabetic() || c == b'_' }
fn ident_char(c: u8) -> bool { c.is_ascii_alphanumeric() || c == b'_' }

/// Longest / most specific first: "if not so" must win over "if not".
const PHRASES: &[(&str, Tok)] = &[
    ("is not equal to", Tok::Ne), ("is equal to", Tok::Eq), ("is bigger than", Tok::Gt),
    ("is smaller than", Tok::Lt), ("is at least", Tok::Ge), ("is at most", Tok::Le),
    ("remainder of", Tok::Remainder), ("divided by", Tok::Divide), ("joined with", Tok::Concat),
    ("and also", Tok::And), ("or else", Tok::Or), ("repeat with", Tok::RepeatWith),
    ("give back", Tok::GiveBack), ("end conloop", Tok::EndConloop), ("end repeat", Tok::EndRepeat),
    ("end make", Tok::EndMake), ("end try", Tok::EndTry), ("end if", Tok::EndIf),
    ("if not so", Tok::IfNotSo), ("if so", Tok::IfSo), ("if not", Tok::IfNot),
];

fn match_phrase(src: &str, start: usize) -> Option<(Tok, usize)> {
    let b = src.as_bytes();
    'outer: for (phrase, tok) in PHRASES {
        let mut i = start;
        for (wi, word) in phrase.split(' ').enumerate() {
            if wi > 0 {
                let s = i;
                while i < b.len() && (b[i] == b' ' || b[i] == b'\t') { i += 1; }
                if i == s { continue 'outer; }
            }
            if !src[i..].starts_with(word) { continue 'outer; }
            i += word.len();
            if i < b.len() && ident_char(b[i]) { continue 'outer; }
        }
        return Some((tok.clone(), i));
    }
    None
}

fn keyword(w: &str) -> Option<Tok> {
    Some(match w {
        "show" => Tok::Show, "ask" => Tok::Ask, "use" => Tok::Use, "call" => Tok::Call,
        "make" => Tok::Make, "with" => Tok::With, "from" => Tok::From, "to" => Tok::To,
        "step" => Tok::Step, "repeat" => Tok::Repeat, "conloop" => Tok::Conloop,
        "stop" => Tok::Stop, "skip" => Tok::Skip, "try" => Tok::Try, "catch" => Tok::Catch,
        "fail" => Tok::Fail, "set" => Tok::Set, "at" => Tok::At, "not" => Tok::Not,
        "plus" => Tok::Plus, "minus" => Tok::Minus, "multiply" => Tok::Multiply,
        _ => return None,
    })
}

pub fn lex(src: &str) -> Result<Vec<Token>, Error> {
    let src = crate::desugar::desugar(src);
    let src = src.as_str();
    let b = src.as_bytes();
    let mut i = 0usize;
    let mut depth = 0i32;
    let mut out: Vec<Token> = Vec::new();

    macro_rules! push {
        ($t:expr, $s:expr, $e:expr) => { out.push(Token { tok: $t, span: Span::new($s, $e) }) };
    }

    while i < b.len() {
        let c = b[i];
        if c == b' ' || c == b'\t' || c == b'\r' { i += 1; continue; }
        if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' { i += 1; }
            continue;
        }
        if c == b'\n' {
            if depth == 0 { push!(Tok::Newline, i, i + 1); }
            i += 1; continue;
        }
        if c.is_ascii_digit() {
            let s = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') { i += 1; }
            let raw = &src[s..i];
            let v: f64 = raw.parse().map_err(|_| {
                Error::new(format!("`{}` is not a number I can read", raw), Span::new(s, i))
                    .with_hint("write numbers like numb(10) or numb(3.5)")
            })?;
            push!(Tok::BareNum(v), s, i);
            continue;
        }
        if ident_start(c) {
            let s = i;
            // After a dot everything is a plain name: call convert.numb(...), call map.set(...)
            if out.last().map(|t| t.tok == Tok::Dot).unwrap_or(false) {
                while i < b.len() && ident_char(b[i]) { i += 1; }
                push!(Tok::Ident(src[s..i].to_string()), s, i);
                continue;
            }
            if let Some((tok, end)) = match_phrase(src, i) { push!(tok, s, end); i = end; continue; }
            while i < b.len() && ident_char(b[i]) { i += 1; }
            let word = &src[s..i];

            if i < b.len() && b[i] == b'(' {
                match word {
                    "numb" => {
                        let open = i; i += 1;
                        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') { i += 1; }
                        let ns = i;
                        if i < b.len() && (b[i] == b'-' || b[i] == b'+') { i += 1; }
                        let ds = i;
                        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') { i += 1; }
                        if i == ds {
                            return Err(Error::new("numb() needs a number inside", Span::new(open, i))
                                .with_hint("write numb(10) or numb(3.5) or numb(-2)"));
                        }
                        let v: f64 = src[ns..i].parse().map_err(|_| {
                            Error::new(format!("`{}` is not a number I can read", &src[ns..i]), Span::new(ns, i))
                                .with_hint("write numb(10) or numb(3.5)")
                        })?;
                        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') { i += 1; }
                        if i >= b.len() || b[i] != b')' {
                            return Err(Error::new("you opened numb( but never closed it", Span::new(open, i.min(b.len())))
                                .with_hint("close it with )  ->  numb(10)"));
                        }
                        i += 1; push!(Tok::Num(v), s, i); continue;
                    }
                    "text" | "script" => {
                        let open = i; i += 1;
                        let mut buf: Vec<u8> = Vec::new();
                        let mut nest = 1usize;
                        let mut closed = false;
                        while i < b.len() {
                            let ch = b[i];
                            if ch == b'\\' && i + 1 < b.len() {
                                let n = b[i + 1];
                                match n {
                                    b'n' => buf.push(b'\n'), b't' => buf.push(b'\t'), b'r' => buf.push(b'\r'),
                                    b'\\' => buf.push(b'\\'), b'(' => buf.push(b'('), b')' => buf.push(b')'),
                                    _ => { buf.push(b'\\'); buf.push(n); }
                                }
                                i += 2; continue;
                            }
                            if ch == b'(' { nest += 1; }
                            if ch == b')' { nest -= 1; if nest == 0 { i += 1; closed = true; break; } }
                            if ch == b'\n' {
                                return Err(Error::new("text(...) cannot cross a line", Span::new(open, i))
                                    .with_hint("use \\n inside the text for a new line"));
                            }
                            buf.push(ch); i += 1;
                        }
                        if !closed {
                            return Err(Error::new("you opened text( but never closed it", Span::new(open, i.min(b.len())))
                                .with_hint("close it with )  ->  text(hello)"));
                        }
                        let content = String::from_utf8(buf)
                            .map_err(|_| Error::new("this text is not valid UTF-8", Span::new(open, i)))?;
                        if word == "text" { push!(Tok::Text(content), s, i); } else { push!(Tok::Script(content), s, i); }
                        continue;
                    }
                    "let" => {
                        let open = i; i += 1;
                        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') { i += 1; }
                        let ns = i;
                        if i >= b.len() || !ident_start(b[i]) {
                            return Err(Error::new("let() needs a name inside", Span::new(open, i.min(b.len())))
                                .with_hint("write let(x) or let(total_score)"));
                        }
                        while i < b.len() && ident_char(b[i]) { i += 1; }
                        let name = src[ns..i].to_string();
                        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') { i += 1; }
                        if i >= b.len() || b[i] != b')' {
                            return Err(Error::new("you opened let( but never closed it", Span::new(open, i.min(b.len())))
                                .with_hint("close it with )  ->  let(x)"));
                        }
                        i += 1; push!(Tok::LetVar(name), s, i); continue;
                    }
                    "list" => { i += 1; depth += 1; push!(Tok::ListStart, s, i); continue; }
                    "map" => { i += 1; depth += 1; push!(Tok::MapStart, s, i); continue; }
                    _ => {}
                }
            }

            match word {
                "tru" => {
                    if src[i..].starts_with("(y)") { i += 3; push!(Tok::True, s, i); }
                    else { return Err(Error::new("tru needs (y) after it", Span::new(s, i)).with_hint("write tru(y) for yes / true")); }
                    continue;
                }
                "fal" => {
                    if src[i..].starts_with("(n)") { i += 3; push!(Tok::False, s, i); }
                    else { return Err(Error::new("fal needs (n) after it", Span::new(s, i)).with_hint("write fal(n) for no / false")); }
                    continue;
                }
                "nul" => {
                    if src[i..].starts_with("()") { i += 2; push!(Tok::Nothing, s, i); }
                    else { return Err(Error::new("nul needs () after it", Span::new(s, i)).with_hint("write nul() for an empty value")); }
                    continue;
                }
                "end" => return Err(Error::new("after `end` I need the block kind", Span::new(s, i))
                    .with_hint("use: end if / end repeat / end conloop / end make / end try")),
                _ => {}
            }

            if let Some(k) = keyword(word) { push!(k, s, i); } else { push!(Tok::Ident(word.to_string()), s, i); }
            continue;
        }

        let s = i;
        match c {
            b'(' => { depth += 1; push!(Tok::LParen, s, i + 1); }
            b')' => { depth -= 1; if depth < 0 { depth = 0; } push!(Tok::RParen, s, i + 1); }
            b',' => push!(Tok::Comma, s, i + 1),
            b'.' => push!(Tok::Dot, s, i + 1),
            b'=' => push!(Tok::Assign, s, i + 1),
            _ => {
                let ch = src[s..].chars().next().unwrap();
                return Err(Error::new(format!("I do not understand the symbol `{}`", ch), Span::new(s, s + ch.len_utf8()))
                    .with_hint("Hydrav uses words: plus, minus, multiply, divided by, is equal to"));
            }
        }
        i += 1;
    }

    push!(Tok::Eof, i, i);
    Ok(out)
}